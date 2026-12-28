//! Stream only the selected timeline audio to a local encoder. FFmpeg writes
//! a seekable file so that it can finalize duration, WAV sizes and MP3 tags.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{ChildStdin, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Export {
    pub format: String,
    pub rate: u32,
    pub channels: u8,
    pub bits: u8,
    pub bitrate: u16,
    pub compression: u8,
}

// Ignore empty and relative PATH entries. In particular, never select a
// program just because it is in the folder of the user's audio project.
fn executable(name: &str) -> Result<PathBuf> {
    let app = env::current_exe()?.with_file_name(name);
    let paths = env::var_os("PATH").unwrap_or_default();
    let installed = env::split_paths(&paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name));
    std::iter::once(app)
        .chain(installed)
        .find(|path| path.is_file())
        .with_context(|| {
            format!("Cannot find {name}. Place it beside AcousticKitty.exe or install FFmpeg on PATH and restart ACOUSTIC KITTY.")
        })
}

// Use a sibling file on the same volume for an atomic final rename.
struct Temporary(PathBuf);

impl Temporary {
    fn reserve(dest: &Path) -> Result<Self> {
        let path = std::path::absolute(dest)?;
        loop {
            let serial = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let candidate = path.with_file_name(format!(
                ".acoustickitty-export-{}-{serial}.tmp",
                std::process::id()
            ));
            match fs::File::create_new(&candidate) {
                Ok(_) => return Ok(Self(candidate)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e).context("Cannot create the export in this folder"),
            }
        }
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl Export {
    pub fn native_wav(&self) -> bool {
        self.format == "wav" && self.rate == 48_000 && self.channels == 2 && self.bits == 16
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.rate, 44_100 | 48_000),
            "Choose 44.1 or 48 kHz"
        );
        ensure!(matches!(self.channels, 1 | 2), "Choose mono or stereo");
        match self.format.as_str() {
            "wav" => ensure!(
                matches!(self.bits, 16 | 24 | 32),
                "Choose 16, 24 or 32-bit PCM"
            ),
            "mp3" => ensure!(
                matches!(self.bitrate, 96 | 128 | 160 | 192 | 224 | 256 | 320),
                "Unsupported MP3 bitrate"
            ),
            "flac" => ensure!(
                self.compression <= 12,
                "FLAC compression must be between 0 and 12"
            ),
            _ => bail!("Choose WAV, MP3 or FLAC"),
        };
        Ok(())
    }

    fn command(&self, dest: &Path) -> Result<Command> {
        self.validate()?;
        let mut cmd = Command::new(executable("ffmpeg.exe")?);
        cmd.creation_flags(CREATE_NO_WINDOW)
            .env_remove("FFREPORT")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-xerror",
                "-abort_on",
                "empty_output",
                "-y",
                "-protocol_whitelist",
                "pipe",
                "-f",
                "s16le",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-i",
                "pipe:0",
                "-map",
                "0:a:0",
                "-map_metadata",
                "-1",
            ])
            .arg("-ar")
            .arg(self.rate.to_string())
            .arg("-ac")
            .arg(self.channels.to_string());
        match self.format.as_str() {
            "wav" => {
                cmd.arg("-c:a")
                    .arg(format!("pcm_s{}le", self.bits))
                    .args(["-rf64", "auto"]);
            }
            "mp3" => {
                cmd.args(["-c:a", "libmp3lame", "-b:a"])
                    .arg(format!("{}k", self.bitrate));
            }
            "flac" => {
                cmd.args(["-c:a", "flac", "-sample_fmt", "s16", "-compression_level"])
                    .arg(self.compression.to_string());
            }
            _ => unreachable!(),
        }
        cmd.arg("-f").arg(&self.format).arg(dest);
        Ok(cmd)
    }

    pub fn encode(
        &self,
        destination: &Path,
        feed: impl FnOnce(&mut ChildStdin) -> Result<()>,
    ) -> Result<()> {
        let temp = Temporary::reserve(destination)?;
        let mut child = self
            .command(&temp.0)?
            .spawn()
            .context("Could not launch FFmpeg")?;
        let mut stderr = child.stderr.take().expect("piped encoder stderr");
        // A busy pipe must never prevent FFmpeg from consuming the PCM stream.
        // Keep the first few diagnostics and drain the rest as encoding runs.
        let diagnostics = thread::Builder::new().spawn(move || {
            let mut log = Vec::new();
            let _ = stderr.by_ref().take(4096).read_to_end(&mut log);
            let _ = io::copy(&mut stderr, &mut io::sink());
            String::from_utf8_lossy(&log).trim().to_owned()
        });
        let diagnostics = match diagnostics {
            Ok(worker) => worker,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e).context("Could not start the encoder status reader");
            }
        };
        let mut stdin = child.stdin.take().expect("piped encoder stdin");
        let submitted = feed(&mut stdin);
        drop(stdin);
        let status = child.wait().context("Could not finish encoding")?;
        let log = diagnostics.join().unwrap_or_default();
        if !status.success() && !log.is_empty() {
            bail!("FFmpeg could not export the audio. {log}");
        }
        submitted.context("Failed to pass audio to FFmpeg")?;
        ensure!(status.success(), "FFmpeg exited with {status}");
        let file = fs::File::options().write(true).open(&temp.0)?;
        ensure!(file.metadata()?.len() > 0, "FFmpeg wrote an empty file");
        file.sync_all()?;
        drop(file);
        fs::rename(&temp.0, destination)
            .context("Could not replace the destination file. It may be in use.")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn profile(format: &str) -> Export {
        Export {
            format: format.into(),
            rate: 48_000,
            channels: 2,
            bits: 16,
            bitrate: 192,
            compression: 5,
        }
    }

    #[test]
    fn valid_options_and_native_wav() {
        assert!(profile("wav").native_wav());
        for mut p in [
            profile("mp3"),
            profile("flac"),
            Export {
                bits: 24,
                ..profile("wav")
            },
        ] {
            assert!(p.validate().is_ok());
            assert!(!p.native_wav());
            p.rate = 0;
            assert!(p.validate().is_err());
        }
        for p in [
            profile("ogg"),
            Export {
                bits: 20,
                ..profile("wav")
            },
            Export {
                channels: 3,
                ..profile("flac")
            },
            Export {
                bitrate: 123,
                ..profile("mp3")
            },
            Export {
                compression: 13,
                ..profile("flac")
            },
        ] {
            assert!(p.validate().is_err());
        }
    }

    #[test]
    #[ignore = "requires FFmpeg and FFprobe on PATH. Encodes one second of silence only"]
    fn inspect_encoded_silence_and_failed_export() -> Result<()> {
        let dest = Temporary::reserve(&env::temp_dir().join("test.wav"))?;
        for p in [
            Export {
                channels: 1,
                rate: 44_100,
                ..profile("wav")
            },
            Export {
                bits: 24,
                ..profile("wav")
            },
            Export {
                bits: 32,
                ..profile("wav")
            },
            Export {
                channels: 1,
                rate: 44_100,
                bitrate: 96,
                ..profile("mp3")
            },
            Export {
                bitrate: 320,
                ..profile("mp3")
            },
            Export {
                channels: 1,
                compression: 0,
                ..profile("flac")
            },
            Export {
                rate: 44_100,
                compression: 12,
                ..profile("flac")
            },
        ] {
            p.encode(&dest.0, |stdin| {
                for _ in 0..100 {
                    stdin.write_all(&[0; 1920])?;
                }
                Ok(())
            })?;
            let out = Command::new(executable("ffprobe.exe")?)
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    "a:0",
                    "-show_streams",
                    "-of",
                    "json",
                ])
                .arg(&dest.0)
                .output()?;
            ensure!(out.status.success(), "FFprobe could not inspect the export");
            let streams: serde_json::Value = serde_json::from_slice(&out.stdout)?;
            let s = &streams["streams"][0];
            assert_eq!(s["sample_rate"], p.rate.to_string());
            assert_eq!(s["channels"], p.channels);
            let seconds = s["duration"].as_str().unwrap().parse::<f64>()?;
            assert!((seconds - 1.).abs() < 0.06);
            match p.format.as_str() {
                "wav" => assert_eq!(s["codec_name"], format!("pcm_s{}le", p.bits)),
                "mp3" => {
                    assert_eq!(s["codec_name"], "mp3");
                    assert_eq!(s["bit_rate"], format!("{}000", p.bitrate));
                }
                "flac" => {
                    assert_eq!(s["codec_name"], "flac");
                    assert_eq!(s["bits_per_raw_sample"], "16");
                    // FLAC does not embed a compression setting in the stream.
                    let cmd = p.command(&dest.0)?;
                    let args = cmd.get_args().collect::<Vec<_>>();
                    assert!(args.windows(2).any(|a| a[0] == "-compression_level"
                        && a[1] == std::ffi::OsStr::new(&p.compression.to_string())));
                }
                _ => unreachable!(),
            }
        }
        let before = fs::read(&dest.0)?;
        assert!(
            profile("mp3")
                .encode(&dest.0, |s| {
                    s.write_all(&[0; 4096])?;
                    bail!("simulated source read failure")
                })
                .is_err()
        );
        assert_eq!(fs::read(&dest.0)?, before);
        Ok(())
    }
}
