//! Streaming preview, synchronized to the Windows render endpoint.
use anyhow::{Context, Result, ensure};
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_FAILED},
        Media::Audio::*,
        System::{
            Com::{
                CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
            },
            Threading::{CreateEventW, WaitForSingleObject},
        },
    },
    core::Owned,
};

const RATE: u32 = 48_000;
const FORMAT: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: WAVE_FORMAT_PCM as u16,
    nChannels: 2,
    nSamplesPerSec: RATE,
    nAvgBytesPerSec: RATE * 4,
    nBlockAlign: 4,
    wBitsPerSample: 16,
    cbSize: 0,
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

// WASAPI clocks can report bytes, frames, or other device-specific units.
// The endpoint clock accounts for output latency. Padding only supplies an
// upper bound in case the clock runs past queued data after an underrun.
fn audible(ticks: u64, frequency: u64, submitted: u64, padding: u32, previous: u64) -> u64 {
    let device = u128::from(ticks) * u128::from(RATE) / u128::from(frequency);
    let consumed = submitted.saturating_sub(u64::from(padding));
    (device.min(u128::from(consumed)) as u64).max(previous)
}

// Release services before the client, and the event handle last.
struct Output {
    render: IAudioRenderClient,
    clock: IAudioClock,
    client: IAudioClient,
    event: Owned<HANDLE>,
    frequency: u64,
    capacity: u32,
}

impl Output {
    fn open() -> Result<Self> {
        unsafe {
            let event = Owned::new(CreateEventW(None, false, false, None)?);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let endpoint = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                    | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                300_000, // Three typical engine periods, keeping live changes responsive.
                0,
                &FORMAT,
                None,
            )?;
            client.SetEventHandle(*event)?;
            let capacity = client.GetBufferSize()?;
            let render = client.GetService()?;
            let clock: IAudioClock = client.GetService()?;
            let frequency = clock.GetFrequency()?;
            ensure!(
                frequency > 0 && capacity > 0,
                "Invalid playback device clock or buffer"
            );
            Ok(Self {
                render,
                clock,
                client,
                event,
                frequency,
                capacity,
            })
        }
    }

    fn submit(&self, samples: &[i16]) -> Result<()> {
        // File I/O and cancellation checks happen before GetBuffer. Only
        // hold the endpoint's writable packet while copying these frames.
        let frames = (samples.len() / 2) as u32;
        unsafe {
            let dest = self.render.GetBuffer(frames)?;
            std::ptr::copy_nonoverlapping(
                samples.as_ptr().cast::<u8>(),
                dest,
                std::mem::size_of_val(samples),
            );
            self.render.ReleaseBuffer(frames, 0)?;
        }
        Ok(())
    }

    fn progress(&self, submitted: u64, previous: u64) -> Result<(u64, u32)> {
        let mut ticks = 0;
        unsafe { self.clock.GetPosition(&mut ticks, None)? };
        let padding = unsafe { self.client.GetCurrentPadding()? };
        Ok((
            audible(ticks, self.frequency, submitted, padding, previous),
            padding,
        ))
    }
}

// A speed of 125 advances exactly 125 hundredths of a source frame per
// device frame. Preserve that fractional phase across packets and turns of
// the knob, and round only when returning an integer editing position.
#[derive(Clone, Copy)]
struct Span {
    device: u64,
    phase: u64,
    percent: u32,
}

impl Span {
    fn phase_at(self, device: u64) -> u64 {
        self.phase
            .saturating_add((device - self.device).saturating_mul(u64::from(self.percent)))
    }
}

// A change affects the next packet we write. The cursor must keep using
// the old speed until the *device* actually reaches that packet.
struct Timeline {
    end_phase: u64,
    submitted: u64,
    spans: VecDeque<Span>,
}

impl Timeline {
    fn new(frames: u64) -> Result<Self> {
        Ok(Self {
            end_phase: frames.checked_mul(100).context("Preview is too long")?,
            submitted: 0,
            spans: VecDeque::new(),
        })
    }

    fn next(&self, percent: u32) -> Span {
        Span {
            device: self.submitted,
            phase: self.spans.back().map_or(0, |s| s.phase_at(self.submitted)),
            percent: percent.clamp(25, 200),
        }
    }

    fn commit(&mut self, span: Span, available: u32) {
        if span.phase < self.end_phase
            && self.spans.back().is_none_or(|s| s.percent != span.percent)
        {
            self.spans.push_back(span);
        }
        self.submitted += u64::from(available);
    }

    // Revised on each speed change. The last, possibly fractional, input
    // frame still consumes a full output frame. Exclude trailing silence.
    fn finish(&self) -> u64 {
        let tail = self.spans.back().unwrap();
        tail.device + (self.end_phase - tail.phase).div_ceil(u64::from(tail.percent))
    }

    fn head(&mut self, played: u64) -> (u64, u64, u32) {
        let device = played.min(self.finish());
        while self.spans.get(1).is_some_and(|s| s.device <= device) {
            self.spans.pop_front();
        }
        let active = self.spans[0];
        (
            active.phase_at(device).min(self.end_phase) / 100,
            device,
            active.percent,
        )
    }
}

const TAPS: usize = 64;

#[derive(Default)]
struct Resampler {
    input: Vec<[i16; 2]>,
    weights: Vec<[f64; TAPS]>,
    filter_speed: u32,
}

impl Resampler {
    // One Blackman-windowed sinc per fractional phase. All slow speeds
    // share the full-band interpolation filter. When speeding up, lower the
    // cutoff with the new Nyquist limit to prevent high notes folding down.
    fn prepare(&mut self, percent: u32) {
        use std::f64::consts::PI;
        let speed = percent.max(100);
        if speed == self.filter_speed {
            return;
        }
        self.filter_speed = speed;
        self.weights.resize(100, [0.; TAPS]);
        let ratio = 100. / f64::from(speed);
        let cutoff = ratio - (1. - ratio).min(0.05);
        for (phase, row) in self.weights.iter_mut().enumerate() {
            for (i, weight) in row.iter_mut().enumerate() {
                let x = PI * (i as f64 - (TAPS / 2 - 1) as f64 - phase as f64 / 100.);
                let sinc = if x == 0. {
                    cutoff
                } else {
                    (cutoff * x).sin() / x
                };
                let angle = x / (TAPS / 2) as f64;
                *weight = sinc * (0.42 + 0.5 * angle.cos() + 0.08 * (2. * angle).cos());
            }
            let sum = row.iter().sum::<f64>();
            for weight in row {
                *weight /= sum;
            }
        }
    }

    fn render(
        &mut self,
        span: Span,
        frames: u64,
        out: &mut [i16],
        read: &mut impl FnMut(u64, &mut [i16]) -> Result<()>,
    ) -> Result<()> {
        let first = span.phase / 100;
        // At 1x use the exact PCM starting at the reported editing frame.
        // The timeline retains any sub-frame remainder for future turns.
        if span.percent == 100 {
            return read(first, out);
        }
        self.prepare(span.percent);
        // Center the filter on the requested source position, reading a
        // small overlap on both sides. Extend the edge samples at the
        // selection boundaries so adjacent, unselected audio cannot leak in.
        let last = span.phase_at(span.device + out.len() as u64 / 2 - 1) / 100;
        let left = TAPS / 2 - 1;
        let start = first.saturating_sub(left as u64);
        let end = (last + (TAPS / 2) as u64 + 1).min(frames);
        let lo = left - (first - start) as usize;
        let hi = lo + (end - start) as usize;
        self.input.resize((last - first) as usize + TAPS, [0; 2]);
        read(start, self.input[lo..hi].as_flattened_mut())?;
        let (a, b) = (self.input[lo], self.input[hi - 1]);
        self.input[..lo].fill(a);
        self.input[hi..].fill(b);

        let mut phase = (span.phase % 100) as usize;
        for pair in out.as_chunks_mut::<2>().0 {
            let mut stereo = [0.; 2];
            let samples = &self.input[phase / 100..];
            for (&weight, &[l, r]) in self.weights[phase % 100].iter().zip(samples) {
                stereo[0] += weight * f64::from(l);
                stereo[1] += weight * f64::from(r);
            }
            *pair = stereo.map(|v| v.round() as i16);
            phase += span.percent as usize;
        }
        Ok(())
    }
}

/// The read buffer contains two i16s per source frame. Progress is
/// (source frame, 48 kHz output frame, speed percent at the playback head),
/// all relative to this preview. Changes affect playback only.
pub fn play(
    frames: u64,
    stop: &AtomicBool,
    speed: &AtomicU32,
    mut read: impl FnMut(u64, &mut [i16]) -> Result<()>,
    mut position: impl FnMut(u64, u64, u32),
) -> Result<()> {
    if frames == 0 || stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut timeline = Timeline::new(frames)?;
    let mut resampler = Resampler::default();
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let _apartment = Apartment;
    let output = Output::open().context("Could not open the default Windows audio output")?;
    let mut scratch = vec![0i16; 2 * output.capacity as usize];
    let mut fill = |timeline: &mut Timeline, available: u32| -> Result<()> {
        let span = timeline.next(speed.load(Ordering::Acquire));
        let remaining = timeline.end_phase.saturating_sub(span.phase);
        let count = remaining
            .div_ceil(u64::from(span.percent))
            .min(u64::from(available)) as usize;
        if count > 0 {
            resampler.render(span, frames, &mut scratch[..count * 2], &mut read)?;
        }
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        // Keep the endpoint running through a short final packet, including
        // a partial resampler block. Tail silence is never part of the preview.
        let packet = &mut scratch[..available as usize * 2];
        packet[count * 2..].fill(0);
        output.submit(packet)?;
        timeline.commit(span, available);
        Ok(())
    };
    fill(&mut timeline, output.capacity)?;
    if timeline.submitted == 0 || stop.load(Ordering::Acquire) {
        return Ok(());
    }
    unsafe { output.client.Start().context("Could not start playback")? };
    let mut played = 0;
    let result = (|| -> Result<()> {
        let mut progress = Instant::now();
        let mut report = progress;
        while !stop.load(Ordering::Acquire) {
            if unsafe { WaitForSingleObject(*output.event, 12) } == WAIT_FAILED {
                return Err(windows_core::Error::from_win32().into());
            }
            if stop.load(Ordering::Acquire) {
                break;
            }
            let (current, padding) = output.progress(timeline.submitted, played)?;
            if current >= timeline.finish() {
                played = timeline.finish();
                break;
            }
            if current > played {
                played = current;
                progress = Instant::now();
            }
            ensure!(
                progress.elapsed() < Duration::from_secs(5),
                "The playback device stopped responding. Check the Windows output device."
            );
            if report.elapsed() >= Duration::from_millis(8) {
                let (source, device, percent) = timeline.head(played);
                position(source, device, percent);
                report = Instant::now();
            }
            let available = output.capacity.saturating_sub(padding);
            if available > 0 && !stop.load(Ordering::Acquire) {
                fill(&mut timeline, available)?;
            }
        }
        Ok(())
    })();
    // Stop freezes the endpoint clock. Read it once more for a precise pause
    // point, even if the user paused between two UI updates.
    let shutdown = unsafe { output.client.Stop() };
    result.context("Playback interrupted")?;
    shutdown?;
    if played < timeline.finish() {
        played = output.progress(timeline.submitted, played)?.0;
    }
    let (source, device, percent) = timeline.head(played);
    position(source, device, percent);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_waits_for_sound_and_caps_at_consumed_frames() {
        // The engine can consume the front of the buffer before it is heard.
        assert_eq!(audible(0, 192000, 2880, 2400, 0), 0);
        assert_eq!(audible(1920, 192000, 2880, 1680, 0), 480);
        // A clock running through a gap cannot move into still-queued audio.
        assert_eq!(audible(2500, 48000, 2880, 960, 480), 1920);
        assert_eq!(audible(440, 44100, 1000, 200, 0), 478);
        assert_eq!(audible(474, 48000, 2880, 1680, 480), 480);
        // Handle large clock values without intermediate integer overflow.
        assert_eq!(audible(u64::MAX, 48000, 1234, 34, 0), 1200);
    }

    #[test]
    fn clock_maps_queued_speed_changes_and_partial_final_packet() -> Result<()> {
        let mut time = Timeline::new(20)?;
        assert_eq!(time.next(0).percent, 25);
        assert_eq!(time.next(999).percent, 200);
        time.commit(time.next(33), 4);
        time.commit(time.next(200), 3);
        assert_eq!(time.next(50).phase, 732);
        time.commit(time.next(50), 30);
        time.commit(time.next(100), 10); // Tail silence must not change the clock.
        assert_eq!(time.head(0), (0, 0, 33));
        assert_eq!(time.head(3), (0, 3, 33));
        assert_eq!(time.head(4), (1, 4, 200));
        assert_eq!(time.head(6), (5, 6, 200));
        assert_eq!(time.head(7), (7, 7, 50));
        assert_eq!(time.head(10), (8, 10, 50));
        assert_eq!(time.head(32), (19, 32, 50));
        assert_eq!(time.head(47), (20, 33, 50));
        assert_eq!(time.spans.len(), 1);
        Ok(())
    }

    // Pure buffer tests. Only the separate silent tests below open a device.
    #[test]
    fn interpolation_preserves_stereo_phase_and_filters_fast_playback() -> Result<()> {
        let mut sampler = Resampler::default();
        let mut out = [[0; 2]; 64];
        let mut read = |start: u64, samples: &mut [i16]| {
            for (i, pair) in samples.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let frame = start as usize + i;
                assert!(frame < 256);
                *pair = [
                    frame as i16 * 100,
                    if frame.is_multiple_of(2) {
                        24000
                    } else {
                        -24000
                    },
                ];
            }
            Ok(())
        };
        for percent in [25, 67, 100, 133, 200] {
            let span = Span {
                // Returning to normal speed after a fractional position
                // must also use the original samples without modification.
                phase: if percent == 100 { 4855 } else { 4800 },
                device: 32,
                percent,
            };
            sampler.render(span, 256, out.as_flattened_mut(), &mut read)?;
            for (i, [l, r]) in out.iter().copied().enumerate() {
                assert!((l - (4800 + i as i16 * percent as i16)).abs() <= 1);
                if percent == 100 {
                    assert_eq!(l, (48 + i as i16) * 100);
                    assert_eq!(r, if i.is_multiple_of(2) { 24000 } else { -24000 });
                } else if percent == 200 {
                    assert!(r.abs() < 8);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn tiny_selections_never_read_outside_the_preview() -> Result<()> {
        let mut sampler = Resampler::default();
        for percent in [25, 37, 50, 99, 100, 101, 200] {
            let mut out = vec![[0; 2]; 100_usize.div_ceil(percent)];
            let span = Span {
                phase: 0,
                device: 0,
                percent: percent as u32,
            };
            sampler.render(span, 1, out.as_flattened_mut(), &mut |start, pair| {
                assert_eq!(start, 0);
                pair.copy_from_slice(&[i16::MIN, i16::MAX]);
                Ok(())
            })?;
            assert!(out.iter().all(|v| *v == [i16::MIN, i16::MAX]));
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires a default Windows playback device"]
    fn silent_preview_and_cancellation() -> Result<()> {
        let stop = AtomicBool::new(false);
        for (frames, percent) in [
            (1, 25),
            (480, 100),
            (2880, 200),
            (6001, 25),
            (12001, 50),
            (12001, 133),
            (48000, 100),
        ] {
            let mut furthest = 0;
            let mut last = 0;
            let mut output = 0;
            let mut reports = 0;
            let started = std::cell::OnceCell::new();
            let mut first = None;
            let mut end = Duration::ZERO;
            let mut earliest = f64::INFINITY;
            play(
                frames,
                &stop,
                &AtomicU32::new(percent),
                |offset, data| {
                    assert!(offset <= furthest);
                    assert_eq!(data.len() % 2, 0);
                    data.fill(0);
                    furthest = offset + data.len() as u64 / 2;
                    assert!(furthest <= frames);
                    started.get_or_init(Instant::now);
                    Ok(())
                },
                |cursor, device, active| {
                    assert_eq!(active, percent);
                    assert!(device >= output);
                    output = device;
                    assert_eq!(cursor, (device * u64::from(percent) / 100).min(frames));
                    assert!((last..=frames).contains(&cursor));
                    end = started.get().unwrap().elapsed();
                    let elapsed_ms = 1000.0 * end.as_secs_f64();
                    let cursor_ms = 1000.0 * device as f64 / f64::from(RATE);
                    earliest = earliest.min(elapsed_ms - cursor_ms);
                    if cursor > 0 {
                        first.get_or_insert(end);
                    }
                    last = cursor;
                    reports += 1;
                },
            )?;
            assert_eq!((furthest, last), (frames, frames));
            assert_eq!(output, (frames * 100).div_ceil(u64::from(percent)));
            println!(
                "{percent}%: {frames} silent frames to {output} device frames, first motion {first:?}, end {end:?}, {reports} updates, minimum elapsed minus position {earliest:.1} ms"
            );
            // Allow for endpoint timer resolution while checking every sample
            // of the cursor, not just the end-of-playback notification.
            assert!(earliest >= -20.0);
        }
        let mut last = 0;
        play(
            u64::from(RATE),
            &stop,
            &AtomicU32::new(50),
            |_, data| {
                data.fill(0);
                Ok(())
            },
            |cursor, device, percent| {
                assert!(cursor >= last);
                assert_eq!((cursor, percent), (device / 2, 50));
                last = cursor;
                if cursor >= 2400 {
                    stop.store(true, Ordering::Release);
                }
            },
        )?;
        println!("Cancelled after {last} silent frames");
        assert!((2400..u64::from(RATE)).contains(&last));
        Ok(())
    }

    #[test]
    #[ignore = "requires a default Windows playback device"]
    fn silent_live_speed_changes() -> Result<()> {
        let speed = AtomicU32::new(100);
        let mut changes = Vec::new();
        let mut last = (0, 0, 100);
        play(
            48000,
            &AtomicBool::new(false),
            &speed,
            |_, data| {
                data.fill(0);
                Ok(())
            },
            |cursor, device, percent| {
                let (prev, clock, old) = last;
                assert!(cursor >= prev && device >= clock);
                if percent == old && cursor < 48000 {
                    let expected = (device - clock) * u64::from(percent) / 100;
                    assert!((cursor - prev).abs_diff(expected) <= 1);
                } else if percent != old {
                    changes.push(percent);
                    println!("Heard {percent}% at output frame {device}, source frame {cursor}");
                }
                if device >= 2400 {
                    match percent {
                        100 => speed.store(25, Ordering::Release),
                        25 => speed.store(200, Ordering::Release),
                        _ => {}
                    }
                }
                last = (cursor, device, percent);
            },
        )?;
        assert_eq!(changes, [25, 200]);
        assert_eq!(last.0, 48000);
        assert!((24000..48000).contains(&last.1));
        Ok(())
    }
}
