//! Auto Record waits for one onset and ends the take at the first sustained pause.
use crate::{
    accumulate_peaks,
    audio::{RATE, Take},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

// Preserve at least 200 ms of source PCM for a later non-destructive trim.
const PRE_ROLL: usize = RATE as usize / 5 * 2;

pub fn validate_lead(ms: u32) -> Result<()> {
    ensure!(
        ms <= 10_000,
        "Auto Record lead-in must be between 0 and 10 seconds"
    );
    Ok(())
}

fn minimum(db: i16) -> Result<u16> {
    ensure!(
        (-90..=-12).contains(&db),
        "Recording threshold must be between -90 and -12 dBFS"
    );
    // Match the meter's dBFS reference. A peak just below the threshold
    // must not start a take or reset the silence timer.
    Ok((32768. * 10_f64.powf(f64::from(db) / 20.)).ceil() as u16)
}

fn peak([l, r]: &[i16; 2]) -> u16 {
    l.unsigned_abs().max(r.unsigned_abs())
}

pub struct Recorder {
    id: u32,
    name: String,
    take: Option<Take>,
    trigger: u16,
    limit: u64,
    quiet_frames: u64,
    leading_frames: u64,
    auto_stopped: bool,
    levels: [u16; 2],
    history: VecDeque<i16>,
    history_samples: usize,
    last: Instant,
    signal: bool,
}

impl Recorder {
    pub fn new(
        id: u32,
        mut name: String,
        threshold: Option<i16>,
        silence_ms: u32,
        lead_ms: u32,
    ) -> Result<Self> {
        validate_lead(lead_ms)?;
        let (take, trigger, limit, history_samples) = if let Some(db) = threshold {
            ensure!(
                (100..=300_000).contains(&silence_ms),
                "Auto Record requires a silence interval of 0.1 to 300 seconds"
            );
            let lead_frames = u64::from(lead_ms) * RATE / 1000;
            (
                None,
                minimum(db)?,
                u64::from(silence_ms) * RATE / 1000,
                PRE_ROLL.max(lead_frames as usize * 2),
            )
        } else {
            (Some(Take::new(id, std::mem::take(&mut name))?), 0, 0, 0)
        };
        Ok(Self {
            id,
            name,
            take,
            trigger,
            limit,
            quiet_frames: 0,
            leading_frames: 0,
            auto_stopped: false,
            levels: [0; 2],
            history: VecDeque::with_capacity(history_samples),
            history_samples,
            last: Instant::now(),
            signal: false,
        })
    }

    pub fn ready_event(&self) -> Value {
        if self.take.is_some() {
            json!({"event":"started","id":self.id,"leadingFrames":self.leading_frames})
        } else {
            json!({"event":"armed","id":self.id})
        }
    }

    fn listen(&mut self, samples: &[i16], send: &impl Fn(Value)) {
        accumulate_peaks(&mut self.levels, samples);
        let keep = &samples[samples.len().saturating_sub(self.history_samples)..];
        let drop = (self.history.len() + keep.len()).saturating_sub(self.history_samples);
        self.history.drain(..drop);
        self.history.extend(keep);
        if self.last.elapsed() >= Duration::from_millis(32) {
            send(json!({"event":"levels","levels":self.levels}));
            self.levels = [0; 2];
            self.last = Instant::now();
        }
    }

    pub fn push(
        &mut self,
        samples: &[i16],
        stop: &AtomicBool,
        send: &impl Fn(Value),
    ) -> Result<()> {
        let (frames, tail) = samples.as_chunks::<2>();
        ensure!(tail.is_empty(), "Incomplete stereo frame");
        if frames.is_empty() || self.auto_stopped {
            return Ok(());
        }
        let starting = self.take.is_none();
        let stopping = stop.load(Ordering::Acquire);
        let onset = if starting {
            if stopping {
                return Ok(());
            }
            let Some(at) = frames.iter().position(|f| peak(f) >= self.trigger) else {
                self.listen(samples, send);
                return Ok(());
            };
            at
        } else {
            0
        };

        // Ignore pre-roll and the part of the first packet before the onset.
        // Only an automatic timeout can trim the end. A manual stop keeps it.
        let mut count = frames.len();
        let mut timed_out = false;
        if !stopping && self.limit > 0 {
            for (i, frame) in frames.iter().enumerate().skip(onset) {
                if peak(frame) >= self.trigger {
                    self.quiet_frames = 0;
                } else {
                    self.quiet_frames += 1;
                    if self.quiet_frames == self.limit {
                        count = i + 1;
                        timed_out = true;
                        break;
                    }
                }
            }
        }
        let data = &samples[..count * 2];
        if let Some(take) = &mut self.take {
            take.append(data)?;
            self.signal |= data.iter().any(|s| s.unsigned_abs() > 2);
        } else {
            let mut take = Take::new(self.id, std::mem::take(&mut self.name))?;
            take.append(self.history.make_contiguous())?;
            take.append(data)?;
            if stop.load(Ordering::Acquire) {
                return Ok(());
            }
            // The packet begins before its first threshold crossing. Include
            // that real prefix once, even if the history is not full yet.
            self.leading_frames = (self.history.len() / 2 + onset) as u64;
            self.history = VecDeque::new();
            self.take = Some(take);
            self.signal = true;
            send(self.ready_event());
        }
        if timed_out {
            // Ignore any later sound in this packet and late capture callbacks.
            self.auto_stopped = true;
            stop.store(true, Ordering::Release);
        } else if starting || self.last.elapsed() >= Duration::from_millis(38) {
            let take = self.take.as_mut().unwrap();
            send(json!({
                "event":"peak","id":self.id,"frames":take.info.frames,
                "peaks":take.peaks.drain(),"signal":self.signal
            }));
            self.last = Instant::now();
        }
        Ok(())
    }

    pub fn finish(self) -> Option<(Take, bool, u64, u64)> {
        let tail = if self.auto_stopped {
            self.quiet_frames
        } else {
            0
        };
        self.take
            .filter(|take| take.info.frames > 0)
            .map(|take| (take, self.signal, tail, self.leading_frames))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Command, Request,
        audio::{Clip, Session},
    };
    use base64::{Engine, engine::general_purpose::STANDARD};
    use std::cell::RefCell;

    #[derive(Default)]
    struct Stream {
        stop: AtomicBool,
        events: RefCell<Vec<Value>>,
    }

    impl Stream {
        fn push(&mut self, recorder: &mut Recorder, samples: &[i16]) -> Result<()> {
            recorder.push(samples, &self.stop, &|v| self.events.borrow_mut().push(v))
        }
    }

    #[test]
    fn optional_threshold_keeps_manual_recording_compatible() -> Result<()> {
        let mut req = json!({
            "op":"record", "seq":1, "target":{"app":31}, "id":7, "name":"Fixture"
        });
        for value in [None, Some(Value::Null), Some(json!(-48))] {
            if let Some(value) = value {
                req["threshold"] = value;
            }
            let Command::Record {
                threshold,
                silence_ms,
                lead_ms,
                ..
            } = serde_json::from_value::<Request>(req.clone())?.command
            else {
                panic!()
            };
            assert_eq!(threshold, req["threshold"].as_i64().map(|v| v as i16));
            assert_eq!(silence_ms, 2000);
            assert_eq!(lead_ms, 0);
        }
        req["lead_ms"] = json!(650);
        assert!(matches!(
            serde_json::from_value::<Request>(req)?.command,
            Command::Record { lead_ms: 650, .. }
        ));
        let mut manual = Recorder::new(7, "Fixture".into(), None, 0, 10_000)?;
        assert_eq!(
            manual.ready_event(),
            json!({"event":"started","id":7,"leadingFrames":0})
        );
        assert_eq!(manual.history.capacity(), 0);
        Stream::default().push(&mut manual, &[0; 8])?;
        let (take, signal, tail, lead) = manual.finish().unwrap();
        assert_eq!(take.info.frames, 4);
        assert_eq!(tail, 0);
        assert_eq!(lead, 0);
        assert!(!signal);
        Ok(())
    }

    #[test]
    fn threshold_uses_absolute_peak_of_either_channel_and_rounds_up() -> Result<()> {
        let mut stream = Stream::default();
        for db in [-91, -11] {
            assert!(Recorder::new(7, String::new(), Some(db), 2000, 0).is_err());
        }
        for ms in [0, 99, 300_001] {
            assert!(Recorder::new(7, String::new(), Some(-48), ms, 0).is_err());
        }
        assert!(Recorder::new(7, String::new(), Some(-48), 2000, 10_001).is_err());
        assert!(Recorder::new(7, String::new(), Some(-48), 2000, u32::MAX).is_err());
        for (db, below, loud) in [
            (-90, 1, [2, 0]),
            (-20, 3276, [0, -3277]),
            (-12, 8230, [-8231, 0]),
            (-12, 0, [0, i16::MIN]),
        ] {
            let mut recorder = Recorder::new(7, String::new(), Some(db), 2000, 0)?;
            stream.push(&mut recorder, &[-below, below])?;
            assert_eq!(recorder.ready_event(), json!({"event":"armed","id":7}));
            stream.push(&mut recorder, &loud)?;
            let (take, signal, tail, lead) = recorder.finish().unwrap();
            assert_eq!(take.info.frames, 2);
            assert_eq!(tail, 0);
            assert_eq!(lead, 1);
            assert!(signal);
        }
        Ok(())
    }

    #[test]
    fn waiting_meters_reset_and_cancellation_discards_late_trigger() -> Result<()> {
        let mut recorder = Recorder::new(7, String::new(), Some(-20), 2000, 0)?;
        let mut stream = Stream::default();
        recorder.last -= Duration::from_millis(40);
        stream.push(&mut recorder, &[-25, 1, 3, 121])?;
        recorder.last -= Duration::from_millis(40);
        stream.push(&mut recorder, &[0, 0])?;
        stream.stop.store(true, Ordering::Release);
        stream.push(&mut recorder, &[i16::MIN, 0])?;
        assert_eq!(
            stream.events.into_inner(),
            [
                json!({"event":"levels","levels":[25,121]}),
                json!({"event":"levels","levels":[0,0]}),
            ]
        );
        assert!(recorder.finish().is_none());
        Ok(())
    }

    #[test]
    fn rolling_history_and_trigger_are_written_once_in_order() -> Result<()> {
        let mut stream = Stream::default();
        let mut recorder = Recorder::new(7, "Fixture".into(), Some(-20), 2000, 0)?;
        let quiet: Vec<i16> = (0..PRE_ROLL + 1000).map(|i| (i % 2000) as i16).collect();
        stream.push(&mut recorder, &quiet)?;
        stream.push(&mut recorder, &[1, -1, 2, -2])?;
        let mut loud = vec![0; PRE_ROLL + 4];
        loud[PRE_ROLL + 1] = i16::MAX;
        stream.push(&mut recorder, &loud)?;
        stream.push(&mut recorder, &[i16::MIN, 5, 0, 0])?;
        let (take, signal, tail, lead) = recorder.finish().unwrap();
        assert_eq!(lead, 9600 + 9600);
        assert_eq!(tail, 0);
        assert!(signal);
        let data = [&quiet[1004..], &[1, -1, 2, -2], &loud, &[i16::MIN, 5, 0, 0]].concat();
        let frames = take.info.frames;
        assert_eq!(frames as usize * 2, data.len());
        let events = stream.events.into_inner();
        assert_eq!(events.iter().filter(|v| v["event"] == "started").count(), 1);
        let peak = events.iter().find(|v| v["event"] == "peak").unwrap();
        assert_eq!(peak["frames"], (PRE_ROLL + loud.len()) / 2);
        let mut session = Session::default();
        session.takes.insert(7, take);
        let mut actual = vec![0; data.len()];
        session.render(
            &[Clip {
                id: 7,
                a: 0,
                b: frames,
            }],
            0,
            &mut actual,
        )?;
        assert_eq!(actual, data);
        Ok(())
    }

    #[test]
    fn lead_in_preserves_exact_history_and_trigger_packet_prefix() -> Result<()> {
        for (ms, retained) in [(50, 9600), (375, 18_000)] {
            let mut stream = Stream::default();
            let mut rec = Recorder::new(1, "Test".into(), Some(-20), 100, ms)?;
            let quiet: Vec<i16> = (0..(retained + 133) * 2)
                .map(|n| (n % 1024) as i16 - 512)
                .collect();
            for packet in quiet.chunks(960) {
                stream.push(&mut rec, packet)?;
                assert!(rec.history.len() <= retained * 2);
            }
            let first = [1, -1, -3276, 7, 11, 22, 0, -3277, 8, 9];
            stream.push(&mut rec, &first)?;
            assert_eq!(rec.history.capacity(), 0);
            let (take, _, tail, lead) = rec.finish().unwrap();
            assert_eq!(lead, retained as u64 + 3);
            assert_eq!(take.info.frames, lead + 2);
            assert_eq!(tail, 0);
            let events = stream.events.into_inner();
            let start = events.iter().find(|v| v["event"] == "started").unwrap();
            assert_eq!(start["leadingFrames"], lead);
            let mut session = Session::default();
            session.takes.insert(1, take);
            let mut pcm = vec![0; (retained + 5) * 2];
            session.render(
                &[Clip {
                    id: 1,
                    a: 0,
                    b: lead + 2,
                }],
                0,
                &mut pcm,
            )?;
            assert_eq!(&pcm[..retained * 2], &quiet[133 * 2..]);
            assert_eq!(&pcm[retained * 2..], &first);
        }
        Ok(())
    }

    #[test]
    fn auto_ends_once_at_the_first_sustained_pause() -> Result<()> {
        let mut stream = Stream::default();
        let mut rec = Recorder::new(1, "Test".into(), Some(-20), 100, 0)?;
        // A quiet pre-roll and a long lead-in cannot cause an early stop.
        stream.push(&mut rec, &vec![0; PRE_ROLL])?;
        let mut first = vec![0; 6000 * 2];
        first.extend([0, -3277]);
        first.extend(vec![3276; 4799 * 2]);
        stream.push(&mut rec, &first)?;
        assert!(!stream.stop.load(Ordering::Acquire));
        // A peak on the other channel resets the timer with one frame left.
        stream.push(&mut rec, &[3277, 0])?;
        let mut last = vec![0; 4800 * 2];
        last.extend([i16::MAX, 0]);
        stream.push(&mut rec, &last)?;
        assert!(stream.stop.load(Ordering::Acquire));
        stream.push(&mut rec, &last)?;
        let (take, signal, tail, lead) = rec.finish().unwrap();
        assert!(signal);
        assert_eq!(tail, 4800);
        assert_eq!(lead, 9600 + 6000);
        assert_eq!(take.info.frames, 9600 + 6000 + 1 + 4799 + 1 + 4800);
        Ok(())
    }

    #[test]
    fn single_packet_stops_at_first_pause_and_keeps_the_source_tail() -> Result<()> {
        let mut stream = Stream::default();
        let mut rec = Recorder::new(1, "Test".into(), Some(-48), 100, 10_000)?;
        let mut packet = vec![0; 2 * (17 + 1 + 4800 + 1 + 4800)];
        packet[2 * 17] = i16::MAX;
        packet[2 * (17 + 4801) + 1] = i16::MIN;
        stream.push(&mut rec, &packet)?;
        assert!(stream.stop.load(Ordering::Acquire));
        let (mut take, _, tail, lead) = rec.finish().unwrap();
        assert_eq!(lead, 17);
        assert_eq!(take.info.frames, 17 + 4801);
        assert_eq!(tail, 4800);
        take.peaks.finish();
        assert_eq!(STANDARD.decode(take.peaks.drain())?.len(), 21 * 8);
        assert_eq!(stream.events.borrow().len(), 1);
        assert_eq!(stream.events.borrow()[0]["leadingFrames"], lead);
        Ok(())
    }

    #[test]
    fn early_stop_keeps_real_leading_frames_only_for_auto_record() -> Result<()> {
        for threshold in [None, Some(-48)] {
            let mut stream = Stream::default();
            let mut rec = Recorder::new(1, String::new(), threshold, 100, 500)?;
            stream.push(&mut rec, &[0, 1, 2, 3, 4, 5])?;
            stream.push(&mut rec, &[6, 7, 8, 9, 0, 32767])?;
            stream.push(&mut rec, &vec![0; 2400 * 2])?;
            if threshold.is_some() {
                stream.stop.store(true, Ordering::Release);
            }
            stream.push(&mut rec, &vec![0; 4800 * 2])?;
            assert_eq!(stream.stop.load(Ordering::Acquire), threshold.is_some());
            let (take, _, tail, lead) = rec.finish().unwrap();
            assert_eq!(take.info.frames, 7206);
            assert_eq!(lead, if threshold.is_some() { 5 } else { 0 });
            assert_eq!(tail, 0);
        }
        Ok(())
    }
}
