use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use windows::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

pub const RATE: u64 = 48_000;
const BLOCK: usize = 240;
const PROJECT: &[u8; 8] = b"SDECK001";
const MAX_EDITS: usize = 120;
const MAX_HEADER: usize = 8 * 1024 * 1024;
static TEMP: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Clip {
    pub id: u32,
    pub a: u64,
    pub b: u64,
}
#[derive(Serialize, Deserialize)]
pub struct Info {
    pub id: u32,
    pub frames: u64,
    pub name: String,
}

#[derive(Default, Serialize, Deserialize, Debug, PartialEq)]
struct View {
    cursor: u64,
    a: u64,
    b: u64,
    begin: u64,
    span: u64,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Snapshot {
    clips: Vec<Clip>,
    #[serde(flatten)]
    view: View,
}

#[derive(Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct History {
    current: View,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    clips: Vec<Clip>,
    takes: Vec<Info>,
    // The original project format did not include edit history.
    #[serde(default)]
    history: History,
}

#[derive(Default)]
pub struct Peaks {
    samples: usize,
    block: [i16; 4],
    pub data: Vec<[i16; 4]>,
}
impl Peaks {
    pub fn push(&mut self, samples: &[i16]) {
        for s in samples.as_chunks::<2>().0 {
            if self.samples == 0 {
                self.block = [s[0], s[0], s[1], s[1]];
            } else {
                self.block[0] = self.block[0].min(s[0]);
                self.block[1] = self.block[1].max(s[0]);
                self.block[2] = self.block[2].min(s[1]);
                self.block[3] = self.block[3].max(s[1]);
            }
            self.samples += 1;
            if self.samples == BLOCK {
                self.finish();
            }
        }
    }
    pub fn finish(&mut self) {
        if self.samples > 0 {
            self.data.push(self.block);
            self.samples = 0;
        }
    }
    pub fn drain(&mut self) -> String {
        let out = STANDARD.encode(bytemuck::cast_slice(&self.data));
        self.data.clear();
        out
    }
}

// All takes stay immutable after recording. Windows removes the scratch files
// when their handles close, including on an unexpected process exit.
pub struct Take {
    pub info: Info,
    pub peaks: Peaks,
    file: Mutex<File>,
}
impl Take {
    pub fn new(id: u32, name: String) -> Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "AcousticKitty-{}-{}.pcm",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
            .share_mode(0)
            .open(path)
            .context("Could not create temporary audio storage")?;
        Ok(Self {
            info: Info {
                id,
                frames: 0,
                name,
            },
            peaks: Peaks::default(),
            file: Mutex::new(file),
        })
    }

    fn file_mut(&mut self) -> Result<&mut File> {
        self.file
            .get_mut()
            .map_err(|_| anyhow::anyhow!("Audio file lock failed"))
    }

    // Playback and zoomed waveform reads share a Windows file cursor. Keep
    // each seek paired with its read, releasing between 64 KiB chunks so a
    // large waveform request need not finish before the next audio packet.
    fn read_frames(&self, start: u64, samples: &mut [i16]) -> Result<()> {
        let mut offset = start * 4;
        for part in bytemuck::cast_slice_mut::<i16, u8>(samples).chunks_mut(64 * 1024) {
            let mut file = self
                .file
                .lock()
                .map_err(|_| anyhow::anyhow!("Audio file lock failed"))?;
            file.seek(SeekFrom::Start(offset))?;
            file.read_exact(part)?;
            offset += part.len() as u64;
        }
        Ok(())
    }

    pub fn append(&mut self, samples: &[i16]) -> Result<()> {
        ensure!(samples.len().is_multiple_of(2), "Incomplete stereo frame");
        self.file_mut()?
            .write_all(bytemuck::cast_slice(samples))
            .context("Could not write recorded audio. Check free space")?;
        self.info.frames += (samples.len() / 2) as u64;
        self.peaks.push(samples);
        Ok(())
    }
    fn from_pcm(input: &mut impl Read, info: Info) -> Result<Self> {
        let mut left = info.frames;
        let mut take = Self::new(info.id, info.name)?;
        let mut buf = vec![0i16; 65536];
        while left > 0 {
            let n = left.min(32768);
            let chunk = &mut buf[..n as usize * 2];
            input
                .read_exact(bytemuck::cast_slice_mut(chunk))
                .context("The audio is incomplete")?;
            take.append(chunk)?;
            left -= n;
        }
        take.peaks.finish();
        Ok(take)
    }
}

#[derive(Default)]
pub struct Session {
    pub takes: BTreeMap<u32, Take>,
}
impl Session {
    pub fn validate(&self, clips: &[Clip]) -> Result<u64> {
        ensure!(!clips.is_empty(), "No audio in this range");
        self.timeline_len(clips)
    }

    fn timeline_len(&self, clips: &[Clip]) -> Result<u64> {
        let mut frames = 0u64;
        for c in clips {
            let t = self.takes.get(&c.id).context("Missing take")?;
            ensure!(c.a < c.b && c.b <= t.info.frames, "Invalid clip boundaries");
            frames = frames
                .checked_add(c.b - c.a)
                .context("Timeline is too long")?;
        }
        Ok(frames)
    }

    // Include the original PCM exactly once for every reachable take, including
    // takes deleted from the timeline or removed by undoing a recording.
    fn project_takes(&self, clips: &[Clip], history: &History) -> Result<BTreeSet<u32>> {
        ensure!(
            history.undo.len() + history.redo.len() <= MAX_EDITS,
            "Too many history entries"
        );
        let mut ids = BTreeSet::new();
        let past_and_future = history
            .undo
            .iter()
            .chain(&history.redo)
            .map(|s| (s.clips.as_slice(), &s.view));
        for (timeline, view) in std::iter::once((clips, &history.current)).chain(past_and_future) {
            let frames = self.timeline_len(timeline)?;
            ensure!(
                view.cursor <= frames
                    && view.a <= view.b
                    && view.b <= frames
                    && view.begin <= frames
                    && view.span <= frames - view.begin
                    && (view.span > 0 || view.begin == 0),
                "Invalid project selection or zoom"
            );
            ids.extend(timeline.iter().map(|c| c.id));
        }
        ensure!(!ids.is_empty(), "No audio in this project or its history");
        Ok(ids)
    }

    // Read one contiguous timeline range even when it spans several takes.
    pub fn render(&self, clips: &[Clip], mut start: u64, mut samples: &mut [i16]) -> Result<()> {
        for c in clips {
            let len = c.b - c.a;
            if start >= len {
                start -= len;
                continue;
            }
            let count = (len - start).min((samples.len() / 2) as u64) as usize;
            let take = self.takes.get(&c.id).context("Missing audio")?;
            let (part, rest) = samples.split_at_mut(count * 2);
            take.read_frames(c.a + start, part)?;
            samples = rest;
            if samples.is_empty() {
                return Ok(());
            }
            start = 0;
        }
        ensure!(samples.is_empty(), "Read past the end of the recording");
        Ok(())
    }

    pub fn detail(&self, clips: &[Clip], pixels: u64) -> Result<String> {
        let frames = self.validate(clips)?;
        ensure!(
            pixels > 0 && pixels <= 8192 && frames <= pixels * BLOCK as u64,
            "Invalid zoom range"
        );
        let mut samples = vec![0i16; 2 * frames as usize];
        self.render(clips, 0, &mut samples)?;
        let mut bars = Vec::with_capacity(pixels as usize);
        for x in 0..pixels {
            let a = x * frames / pixels;
            let b = ((x + 1) * frames / pixels).max(a + 1);
            let mut minmax = [i16::MAX, i16::MIN, i16::MAX, i16::MIN];
            for f in samples[a as usize * 2..b as usize * 2].as_chunks::<2>().0 {
                minmax[0] = minmax[0].min(f[0]);
                minmax[1] = minmax[1].max(f[0]);
                minmax[2] = minmax[2].min(f[1]);
                minmax[3] = minmax[3].max(f[1]);
            }
            bars.push(minmax);
        }
        Ok(STANDARD.encode(bytemuck::cast_slice(&bars)))
    }

    pub fn export(&mut self, clips: &[Clip], dest: &Path, history: Option<History>) -> Result<()> {
        atomic_file(dest, |mut w| {
            if let Some(history) = history {
                let ids = self.project_takes(clips, &history)?;
                let mut manifest = Manifest {
                    clips: clips.to_vec(),
                    takes: vec![],
                    history,
                };
                for id in ids {
                    let info = &self.takes[&id].info;
                    manifest.takes.push(Info {
                        id,
                        name: info.name.clone(),
                        frames: info.frames,
                    });
                }
                let json = serde_json::to_vec(&manifest)?;
                ensure!(json.len() <= MAX_HEADER, "Too many edits in this project");
                w.write_all(PROJECT)?;
                w.write_all(&(json.len() as u32).to_le_bytes())?;
                w.write_all(&json)?;
                for info in manifest.takes {
                    self.copy_clip(
                        Clip {
                            id: info.id,
                            a: 0,
                            b: info.frames,
                        },
                        &mut w,
                    )?;
                }
            } else {
                let frames = self.validate(clips)?;
                ensure!(
                    frames <= (u32::MAX as u64 - 36) / 4,
                    "WAV is limited to 4 GB. Save your project and export shorter selections."
                );
                let bytes = (frames * 4) as u32;
                w.write_all(b"RIFF")?;
                w.write_all(&(bytes + 36).to_le_bytes())?;
                w.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
                w.write_all(&(RATE as u32).to_le_bytes())?;
                w.write_all(&(RATE as u32 * 4).to_le_bytes())?;
                w.write_all(b"\x04\0\x10\0data")?;
                w.write_all(&bytes.to_le_bytes())?;
                for &c in clips {
                    self.copy_clip(c, &mut w)?;
                }
            }
            Ok(())
        })
    }
    pub fn export_audio(
        &mut self,
        clips: &[Clip],
        dest: &Path,
        preset: &crate::encoders::Export,
    ) -> Result<()> {
        preset.validate()?;
        let frames = self.validate(clips)?;
        if preset.native_wav() {
            return self.export(clips, dest, None);
        }
        if preset.format == "wav" {
            let bytes = (frames as u128 * preset.rate as u128).div_ceil(RATE as u128)
                * preset.channels as u128
                * (preset.bits / 8) as u128;
            ensure!(
                bytes <= (u32::MAX - 4096) as u128,
                "WAV is limited to 4 GB. Export a shorter selection."
            );
        }
        preset.encode(dest, |pipe| {
            for &clip in clips {
                self.copy_clip(clip, pipe)?;
            }
            Ok(())
        })
    }
    fn copy_clip(&mut self, c: Clip, output: &mut impl Write) -> Result<()> {
        let file = self
            .takes
            .get_mut(&c.id)
            .context("Missing take")?
            .file_mut()?;
        file.seek(SeekFrom::Start(c.a * 4))?;
        let bytes = (c.b - c.a) * 4;
        ensure!(
            std::io::copy(&mut file.take(bytes), output)? == bytes,
            "Incomplete audio data"
        );
        Ok(())
    }

    pub fn open(path: &Path) -> Result<(Self, Vec<Clip>, History)> {
        let mut input = BufReader::new(File::open(path)?);
        let size = input.get_ref().metadata()?.len();
        let mut header = [0; 12];
        input.read_exact(&mut header)?;
        let mut session = Session::default();
        let (clips, history) = if &header[..8] == PROJECT {
            let len = u32::from_le_bytes(header[8..].try_into()?) as usize;
            ensure!(len <= MAX_HEADER, "Project header is too large");
            let mut json = vec![0; len];
            input.read_exact(&mut json)?;
            let manifest: Manifest = serde_json::from_slice(&json)?;
            for info in manifest.takes {
                ensure!(
                    info.frames > 0
                        && info.frames <= size / 4
                        && info.id > 0
                        && info.id < 1_000_000
                        && info.name.len() < 4096
                        && !session.takes.contains_key(&info.id),
                    "Corrupt project"
                );
                session
                    .takes
                    .insert(info.id, Take::from_pcm(&mut input, info)?);
            }
            (manifest.clips, manifest.history)
        } else {
            ensure!(
                &header[..4] == b"RIFF" && &header[8..] == b"WAVE",
                "Choose an ACOUSTIC KITTY project or 48 kHz stereo PCM WAV file"
            );
            let mut fmt = false;
            let frames = loop {
                let mut chunk = [0; 8];
                input.read_exact(&mut chunk).context("WAV data missing")?;
                let len = u32::from_le_bytes(chunk[4..].try_into()?) as u64;
                let at = input.stream_position()?;
                ensure!(at + len <= size, "Truncated WAV file");
                match &chunk[..4] {
                    b"fmt " if len >= 16 => {
                        let mut data = [0; 16];
                        input.read_exact(&mut data)?;
                        ensure!(
                            data[..4] == [1, 0, 2, 0]
                                && data[4..8] == 48000u32.to_le_bytes()
                                && data[12..] == [4, 0, 16, 0],
                            "Open a 48 kHz, 16-bit stereo PCM WAV or an ACOUSTIC KITTY project"
                        );
                        fmt = true;
                    }
                    b"data" if fmt => {
                        ensure!(len > 0 && len.is_multiple_of(4), "Empty or incomplete WAV");
                        break len / 4;
                    }
                    _ => {}
                }
                input.seek(SeekFrom::Start(at + len + len % 2))?;
            };
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            session.takes.insert(
                1,
                Take::from_pcm(
                    &mut input,
                    Info {
                        id: 1,
                        name,
                        frames,
                    },
                )?,
            );
            (
                vec![Clip {
                    id: 1,
                    a: 0,
                    b: frames,
                }],
                History::default(),
            )
        };
        session.project_takes(&clips, &history)?;
        Ok((session, clips, history))
    }
}

pub(crate) fn atomic_file(
    dest: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> Result<()>,
) -> Result<()> {
    let temp = dest.with_file_name(format!(
        ".acoustickitty-{}-{}.tmp",
        std::process::id(),
        TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let file = File::create_new(&temp)?;
    let result = (|| {
        let mut out = BufWriter::with_capacity(256 * 1024, file);
        write(&mut out)?;
        out.flush()?;
        out.get_ref().sync_all()?;
        drop(out);
        fs::rename(&temp, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;
