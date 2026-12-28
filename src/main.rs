#![windows_subsystem = "windows"]
mod audio;
mod capture;
mod encoders;
mod inputs;
mod playback;
mod sources;
mod trigger;

use anyhow::{Context, Result, ensure};
use audio::{Clip, History, Session};
use base64::{Engine, engine::general_purpose::STANDARD};
use rfd::FileDialog;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::{
        Arc, RwLock, TryLockError,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::IconExtWindows,
    window::{Icon, Theme, WindowBuilder},
};
use wry::{Rect, WebContext, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

const APP_DIR: &str = "AcousticKitty";

fn local_app_data() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os("LOCALAPPDATA").context("Local app data folder unavailable")?,
    ))
}

#[derive(Serialize, Deserialize)]
struct Preferences {
    format: String,
    wav: encoders::Export,
    mp3: encoders::Export,
    flac: encoders::Export,
    delay: u16,
    #[serde(default = "default_threshold")]
    threshold: i16,
    #[serde(default = "default_silence_ms", rename = "silenceMs")]
    silence_ms: u32,
    #[serde(default, rename = "leadMs")]
    lead_ms: u32,
    #[serde(default, rename = "tailMs")]
    tail_ms: u32,
}

fn default_threshold() -> i16 {
    -48
}

fn default_silence_ms() -> u32 {
    2000
}

impl Preferences {
    fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.format.as_str(), "wav" | "mp3" | "flac"),
            "Unknown audio format"
        );
        ensure!(
            self.delay <= 500,
            "Playhead delay must be between 0 and 500 ms"
        );
        ensure!(
            (-90..=-12).contains(&self.threshold),
            "Audio threshold must be between -90 and -12 dBFS"
        );
        ensure!(
            (100..=300_000).contains(&self.silence_ms),
            "Auto Stop requires 0.1 to 300 seconds of silence"
        );
        trigger::validate_lead(self.lead_ms)?;
        ensure!(
            self.tail_ms <= self.silence_ms,
            "The silence left at the end cannot exceed the Auto Stop interval"
        );
        for (name, profile) in [("wav", &self.wav), ("mp3", &self.mp3), ("flac", &self.flac)] {
            ensure!(profile.format == name, "Wrong format for {name} settings");
            profile.validate()?;
        }
        Ok(())
    }
    fn load(root: &Path) -> Option<Self> {
        // Use the previous app's settings only until the first save under the new name.
        let data = match fs::read(root.join(APP_DIR).join("settings.json")) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::read(root.join("SpliceDeck").join("settings.json")).ok()?
            }
            Err(_) => return None,
        };
        let prefs: Self = serde_json::from_slice(&data).ok()?;
        prefs.validate().ok()?;
        Some(prefs)
    }
    fn store(&self, root: &Path) -> Result<()> {
        self.validate()?;
        let dir = root.join(APP_DIR);
        fs::create_dir_all(&dir)?;
        audio::atomic_file(&dir.join("settings.json"), |out| {
            serde_json::to_writer_pretty(out, self)?;
            Ok(())
        })
    }
}

// The editor can request this one link, never supply a shell target or arguments.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GitHubLink {}

impl GitHubLink {
    fn open(self) -> Result<Value> {
        use windows::{
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
            core::{HSTRING, w},
        };
        const URL: &str = env!("CARGO_PKG_REPOSITORY");
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(URL),
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        ensure!(
            result.0 as isize > 32,
            "Could not open the default browser. Visit {URL}"
        );
        Ok(Value::Null)
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Command {
    List,
    Inputs,
    GitHub(GitHubLink),
    New,
    Open,
    Settings {
        prefs: Box<Preferences>,
    },
    Save {
        clips: Vec<Clip>,
        name: String,
        project: bool,
        history: Option<History>,
        preset: Option<encoders::Export>,
    },
    Test {
        target: capture::Target,
    },
    Record {
        target: capture::Target,
        id: u32,
        name: String,
        threshold: Option<i16>,
        #[serde(default = "default_silence_ms")]
        silence_ms: u32,
        #[serde(default)]
        lead_ms: u32,
    },
    Play {
        clips: Vec<Clip>,
        speed: u32,
    },
    Speed {
        percent: u32,
    },
    Stop,
    Detail {
        clips: Vec<Clip>,
        pixels: u64,
    },
    Exit,
}
#[derive(Deserialize)]
struct Request {
    seq: u32,
    #[serde(flatten)]
    command: Command,
}

enum Ui {
    Message(Value),
    Quit,
}
type Proxy = EventLoopProxy<Ui>;

fn reply(proxy: &Proxy, seq: u32, result: Result<Value>) {
    let response = match result {
        Ok(value) => json!({"seq":seq,"value":value}),
        Err(e) => json!({"seq":seq,"error":format!("{e:#}")}),
    };
    let _ = proxy.send_event(Ui::Message(response));
}

fn accumulate_peaks(levels: &mut [u16; 2], data: &[i16]) {
    for [l, r] in data.as_chunks::<2>().0 {
        levels[0] = levels[0].max(l.unsigned_abs());
        levels[1] = levels[1].max(r.unsigned_abs());
    }
}

fn waveform_detail(shared: &RwLock<Session>, clips: &[Clip], pixels: u64) -> Result<Value> {
    match shared.try_read() {
        Ok(session) => Ok(Value::String(session.detail(clips, pixels)?)),
        // New/open/record can hold the writer for a long time. Discard a
        // stale request rather than applying it to a replacement session.
        Err(TryLockError::WouldBlock) => Ok(Value::Null),
        Err(TryLockError::Poisoned(_)) => anyhow::bail!("Audio session unavailable"),
    }
}

fn run_command(
    shared: &RwLock<Session>,
    cmd: Command,
    dialog: FileDialog,
    stop: &AtomicBool,
    speed: &AtomicU32,
    send: impl Fn(Value),
) -> Result<Value> {
    if let Command::Play { clips, .. } = cmd {
        let session = shared
            .read()
            .map_err(|_| anyhow::anyhow!("Audio session unavailable"))?;
        let frames = session.validate(&clips)?;
        playback::play(
            frames,
            stop,
            speed,
            |at, data| session.render(&clips, at, data),
            |at, device, speed| {
                let stamp_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs_f64()
                    * 1000.0;
                send(json!({
                    "event":"position","at":at,"device":device,
                    "speed":speed,"stampMs":stamp_ms
                }))
            },
        )?;
        return Ok(json!({"stopped":stop.load(Ordering::Acquire)}));
    }
    let mut writer = shared
        .write()
        .map_err(|_| anyhow::anyhow!("Audio session unavailable"))?;
    let session = &mut *writer;
    match cmd {
        Command::Settings { prefs } => {
            prefs
                .store(&local_app_data()?)
                .context("Could not save settings")?;
            Ok(Value::Null)
        }
        Command::New => {
            session.takes.clear();
            Ok(Value::Null)
        }
        Command::Open => {
            let Some(path) = dialog
                .set_title("Open a session or a recording")
                .add_filter("ACOUSTIC KITTY project or WAV", &["sdeck", "wav"])
                .pick_file()
            else {
                return Ok(Value::Null);
            };
            let (mut opened, clips, history) = Session::open(&path)?;
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let mut takes = Vec::new();
            for take in opened.takes.values_mut() {
                takes.push(&take.info);
                // Keep large waveforms below individual WebView message limits.
                for part in take.peaks.data.chunks(32_768) {
                    send(
                        json!({"event":"load","id":take.info.id,"peaks":STANDARD.encode(bytemuck::cast_slice(part))}),
                    );
                }
                take.peaks = Default::default();
            }
            let response = json!({"name":name,"clips":clips,"takes":takes,"history":history});
            *session = opened;
            Ok(response)
        }
        Command::Save {
            clips,
            name,
            project,
            history,
            preset,
        } => {
            ensure!(
                project == history.is_some() && project != preset.is_some(),
                "Incorrect save format"
            );
            let (label, ext) = match preset.as_ref() {
                None => ("ACOUSTIC KITTY project", "sdeck"),
                Some(p) => {
                    p.validate()?;
                    match p.format.as_str() {
                        "mp3" => ("MP3 audio", "mp3"),
                        "flac" => ("FLAC lossless audio", "flac"),
                        "wav" => ("PCM WAV", "wav"),
                        _ => anyhow::bail!("Unknown export format"),
                    }
                }
            };
            let name: String = name
                .chars()
                .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
                .take(120)
                .collect();
            let stem = if name.trim().is_empty() {
                "Recording"
            } else {
                name.trim()
            };
            let Some(path) = dialog
                .set_title(if project {
                    "Save project"
                } else {
                    "Export audio"
                })
                .add_filter(label, &[ext])
                .set_file_name(format!("{stem}.{ext}"))
                .save_file()
            else {
                return Ok(Value::Null);
            };
            ensure!(
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext)),
                "Choose a filename ending in .{ext}"
            );
            if let Some(profile) = preset {
                send(json!({"event":"encoding"}));
                session
                    .export_audio(&clips, &path, &profile)
                    .with_context(|| format!("Could not export {}", ext.to_uppercase()))?;
            } else {
                session
                    .export(&clips, &path, history)
                    .context("Could not save the project")?;
            }
            Ok(
                json!({"file":path.file_name().unwrap_or_default().to_string_lossy(),"name":path.file_stem().unwrap_or_default().to_string_lossy()}),
            )
        }
        Command::Test { target } => {
            if let capture::Target::App(pid) = &target {
                ensure!(*pid != std::process::id(), "Choose another running app");
            }
            // Metering shares the capture path, but never allocates a Take,
            // writes audio, or transmits samples to the interface.
            let mut last = Instant::now();
            let mut levels = [0u16; 2];
            capture::record(
                target,
                stop,
                || send(json!({"event":"started"})),
                |data| {
                    accumulate_peaks(&mut levels, data);
                    if last.elapsed() >= Duration::from_millis(32) {
                        send(json!({"event":"levels","levels":levels}));
                        levels = [0; 2];
                        last = Instant::now();
                    }
                    Ok(())
                },
            )?;
            Ok(Value::Null)
        }
        Command::Record {
            target,
            id,
            name,
            threshold,
            silence_ms,
            lead_ms,
        } => {
            if let capture::Target::App(pid) = &target {
                ensure!(*pid != std::process::id(), "Choose another running app");
            }
            ensure!(!session.takes.contains_key(&id), "Take already exists");
            let mut recorder = trigger::Recorder::new(id, name, threshold, silence_ms, lead_ms)?;
            let mut ready = recorder.ready_event();
            let result = capture::record(
                target,
                stop,
                || send(ready.take()),
                |s| recorder.push(s, stop, &send),
            );
            let Some((mut take, signal, quiet_frames, leading_frames)) = recorder.finish() else {
                if stop.load(Ordering::Acquire) {
                    return Ok(Value::Null);
                }
                result?;
                return Ok(Value::Null);
            };
            take.peaks.finish();
            let id = take.info.id;
            let warning = result.err().map(|e| format!("{e:#}"));
            let response = json!({
                "id":id,"frames":take.info.frames,"peaks":take.peaks.drain(),"signal":signal,
                "quietFrames":quiet_frames,"leadingFrames":leading_frames,"warning":warning
            });
            session.takes.insert(id, take);
            Ok(response)
        }
        _ => unreachable!(),
    }
}

fn bounds(size: PhysicalSize<u32>) -> Rect {
    Rect {
        position: PhysicalPosition::new(0, 0).into(),
        size: size.into(),
    }
}

fn start() -> Result<()> {
    let event_loop = EventLoopBuilder::<Ui>::with_user_event().build();
    let window = Arc::new(
        WindowBuilder::new()
            .with_title("ACOUSTIC KITTY")
            .with_theme(Some(Theme::Dark))
            .with_window_icon(Icon::from_resource(32512, None).ok())
            .with_inner_size(LogicalSize::new(1160., 740.))
            .with_min_inner_size(LogicalSize::new(830., 548.))
            .build(&event_loop)?,
    );
    let proxy = event_loop.create_proxy();
    let parent = window.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    let speed = Arc::new(AtomicU32::new(100));
    let preview_speed = speed.clone();
    let session = Arc::new(RwLock::new(Session::default()));
    // Playback occupies the audio worker for the whole preview. A single
    // bounded queue lets zoom requests run concurrently without blocking IPC.
    let (details, requests) = mpsc::sync_channel::<(u32, Vec<Clip>, u64)>(8);
    let waveform = session.clone();
    let responses = proxy.clone();
    thread::spawn(move || {
        while let Ok((seq, clips, pixels)) = requests.recv() {
            reply(&responses, seq, waveform_detail(&waveform, &clips, pixels));
        }
    });
    let events = proxy.clone();
    let (sender, receiver) = mpsc::channel::<(Request, FileDialog)>();
    thread::spawn(move || {
        while let Ok((Request { seq, command }, dialog)) = receiver.recv() {
            let result = run_command(
                &session,
                command,
                dialog,
                &cancel,
                &preview_speed,
                |mut value| {
                    value["seq"] = json!(seq);
                    let _ = events.send_event(Ui::Message(value));
                },
            );
            reply(&events, seq, result);
        }
    });

    let root = local_app_data()?;
    let mut context = WebContext::new(Some(root.join(APP_DIR).join("WebView")));
    let html = include_str!("../ui/index.html")
        .replace("{{APP_VERSION}}", env!("CARGO_PKG_VERSION"))
        .replace(
            "{{APP_ICON}}",
            &STANDARD.encode(include_bytes!("../icon.ico")),
        )
        .replace(
            "/*PREFS*/",
            &format!(
                "window.initialPreferences={};",
                serde_json::to_string(&Preferences::load(&root))?
            ),
        )
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("/*MODEL*/", include_str!("../ui/model.js"))
        .replace("/*APP*/", include_str!("../ui/app.js"));
    let document_url = format!(
        "data:text/html;charset=utf-8;base64,{}",
        STANDARD.encode(&html)
    );
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_background_color((22, 23, 26, 255))
        .with_html(html)
        .with_navigation_handler(move |url| url == "about:blank" || url == document_url)
        .with_default_context_menus(false)
        .with_browser_accelerator_keys(false)
        .with_bounds(bounds(window.inner_size()))
        .with_ipc_handler(move |msg| {
            let Ok(req) = serde_json::from_str::<Request>(msg.body()) else {
                return;
            };
            let seq = req.seq;
            match req.command {
                Command::GitHub(link) => reply(&proxy, seq, link.open()),
                Command::List => {
                    let p = proxy.clone();
                    thread::spawn(move || reply(&p, seq, sources::list().map(|v| json!(v))));
                }
                Command::Inputs => {
                    let p = proxy.clone();
                    thread::spawn(move || reply(&p, seq, inputs::list().map(|v| json!(v))));
                }
                Command::Detail { clips, pixels } => match details.try_send((seq, clips, pixels)) {
                    Ok(()) => {}
                    Err(mpsc::TrySendError::Full(_)) => reply(&proxy, seq, Ok(Value::Null)),
                    Err(mpsc::TrySendError::Disconnected(_)) => {
                        reply(&proxy, seq, Err(anyhow::anyhow!("Waveform worker stopped")))
                    }
                },
                Command::Stop => {
                    stop.store(true, Ordering::Release);
                }
                // Live controls must bypass the queue while the audio worker
                // is busy rendering or capturing the current stream.
                Command::Speed { percent } => {
                    speed.store(percent.clamp(25, 200), Ordering::Release);
                }
                Command::Exit => {
                    stop.store(true, Ordering::Release);
                    let _ = proxy.send_event(Ui::Quit);
                }
                _ => {
                    if let Command::Play { speed: percent, .. } = &req.command {
                        speed.store((*percent).clamp(25, 200), Ordering::Release);
                    }
                    if matches!(
                        req.command,
                        Command::Play { .. } | Command::Record { .. } | Command::Test { .. }
                    ) {
                        stop.store(false, Ordering::Release);
                    }
                    let dialog = FileDialog::new().set_parent(parent.as_ref());
                    if sender.send((req, dialog)).is_err() {
                        reply(
                            &proxy,
                            seq,
                            Err(anyhow::anyhow!(
                                "The audio worker stopped. Restart ACOUSTIC KITTY."
                            )),
                        );
                    }
                }
            }
        })
        .build_as_child(window.as_ref())?;
    let _ = webview.focus();
    event_loop.run(move |event,_,flow|{
        *flow=ControlFlow::Wait;
        match event{
            Event::UserEvent(Ui::Message(v))=>{let _=webview.evaluate_script(&format!("window.deliver({v})"));}
            Event::UserEvent(Ui::Quit)=>*flow=ControlFlow::Exit,
            Event::WindowEvent{event:WindowEvent::Resized(s),..} if s.width>0 && s.height>0=>{let _=webview.set_bounds(bounds(s));}
            Event::WindowEvent{event:WindowEvent::Moved(_),..}=>{let _=unsafe{webview.controller().NotifyParentWindowPositionChanged()};}
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>{let _=webview.evaluate_script("if(window.requestClose)window.requestClose();else window.ipc.postMessage('{\"seq\":0,\"op\":\"exit\"}')");}
            _=>{}
        }
    })
}
fn main() {
    if let Err(e) = start() {
        rfd::MessageDialog::new()
            .set_title("ACOUSTIC KITTY")
            .set_level(rfd::MessageLevel::Error)
            .set_description(format!("{e:#}"))
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_command_takes_no_destination_or_arguments() -> Result<()> {
        let request = json!({"op":"github","seq":7});
        assert!(matches!(
            serde_json::from_value::<Request>(request.clone())?.command,
            Command::GitHub(_)
        ));
        for key in ["url", "file", "args"] {
            let mut extra = request.clone();
            extra[key] = json!("unexpected");
            assert!(serde_json::from_value::<Request>(extra).is_err());
        }
        Ok(())
    }

    #[test]
    fn detail_reads_alongside_playback_and_skips_session_replacement() -> Result<()> {
        let mut session = Session::default();
        let mut take = audio::Take::new(1, "Fixture".into())?;
        take.append(&[-2, 8, 22, -7])?;
        session.takes.insert(1, take);
        let shared = RwLock::new(session);
        let clips = [Clip { id: 1, a: 0, b: 2 }];
        let preview = shared.read().unwrap();
        let expected = preview.detail(&clips, 1)?;
        let detail = thread::scope(|s| {
            s.spawn(|| waveform_detail(&shared, &clips, 1))
                .join()
                .unwrap()
        })?;
        assert_eq!(detail, expected);
        drop(preview);
        let writer = shared.write().unwrap();
        assert!(waveform_detail(&shared, &clips, 1)?.is_null());
        drop(writer);
        assert_eq!(waveform_detail(&shared, &clips, 1)?, expected);
        Ok(())
    }

    fn older_settings() -> Value {
        let profile = |format: &str| {
            json!({
                "format":format, "rate":44100, "channels":1, "bits":24, "bitrate":320, "compression":8
            })
        };
        json!({
            "format":"flac","delay":95,"wav":profile("wav"),"mp3":profile("mp3"),"flac":profile("flac")
        })
    }

    #[test]
    fn settings_fall_back_to_splicedeck_but_save_separately() -> Result<()> {
        let root = env::temp_dir().join(format!(
            "acoustickitty-settings-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        fs::create_dir(&root)?;
        let old = root.join("SpliceDeck");
        let new = root.join("AcousticKitty");
        let original = serde_json::to_vec(&older_settings())?;
        fs::create_dir(&old)?;
        fs::write(old.join("settings.json"), &original)?;
        let mut prefs = Preferences::load(&root).context("Missing legacy settings")?;
        assert_eq!(prefs.delay, 95);
        assert!(!new.exists());
        prefs.delay = 120;
        prefs.store(&root)?;
        assert_eq!(Preferences::load(&root).unwrap().delay, 120);
        assert_eq!(fs::read(old.join("settings.json"))?, original);
        // A damaged new file must not resurrect obsolete settings.
        fs::write(new.join("settings.json"), b"{")?;
        assert!(Preferences::load(&root).is_none());
        for dir in [old, new] {
            fs::remove_file(dir.join("settings.json"))?;
            fs::remove_dir(dir)?;
        }
        fs::remove_dir(root)?;
        Ok(())
    }

    #[test]
    fn older_settings_keep_their_profiles_and_gain_a_trigger_threshold() -> Result<()> {
        let mut prefs: Preferences = serde_json::from_value(older_settings())?;
        prefs.validate()?;
        assert_eq!(prefs.threshold, -48);
        assert_eq!(prefs.silence_ms, 2000);
        assert_eq!(prefs.lead_ms, 0);
        assert_eq!(prefs.tail_ms, 0);
        prefs.lead_ms = 10_001;
        assert!(prefs.validate().is_err());
        prefs.lead_ms = 10_000;
        prefs.validate()?;
        let stored = serde_json::to_value(&prefs)?;
        assert_eq!(stored["leadMs"], 10_000);
        assert_eq!(
            serde_json::from_value::<Preferences>(stored)?.lead_ms,
            10_000
        );
        prefs.silence_ms = 99;
        assert!(prefs.validate().is_err());
        prefs.silence_ms = 300_001;
        assert!(prefs.validate().is_err());
        prefs.silence_ms = 1500;
        prefs.tail_ms = 1501;
        assert!(prefs.validate().is_err());
        prefs.tail_ms = 1500;
        prefs.validate()?;
        prefs.tail_ms = 125;
        prefs.validate()?;
        assert_eq!(serde_json::to_value(&prefs)?["tailMs"], 125);
        assert_eq!(serde_json::to_value(&prefs)?["silenceMs"], 1500);
        assert_eq!(prefs.delay, 95);
        assert_eq!(prefs.mp3.bitrate, 320);
        prefs.threshold = -91;
        assert!(prefs.validate().is_err());
        prefs.threshold = -11;
        assert!(prefs.validate().is_err());
        Ok(())
    }

    #[test]
    fn meter_preserves_full_scale_and_peaks_across_packets() {
        let mut levels = [0; 2];
        accumulate_peaks(&mut levels, &[0, 0, i16::MIN, 4, 1, -13]);
        assert_eq!(levels, [32768, 13]);
        accumulate_peaks(&mut levels, &[12, i16::MAX, 0, 0]);
        assert_eq!(levels, [32768, 32767]);
    }

    #[test]
    fn source_requests_are_mutually_exclusive() {
        let record = |target: Value| {
            serde_json::from_value::<Request>(json!({
                "op":"record", "seq":42, "name":"Test", "id":1, "target":target
            }))
            .map(|r| r.command)
        };
        assert!(matches!(
            record(json!({"app":31})),
            Ok(Command::Record {
                target: capture::Target::App(31),
                ..
            })
        ));
        assert!(
            matches!(record(json!({"input":"test-id"})), Ok(Command::Record {target:capture::Target::Input(id),..}) if id=="test-id")
        );
        assert!(record(json!({"input":"test-id", "app":31})).is_err());
        assert!(record(json!({})).is_err());
        assert!(matches!(
            serde_json::from_value::<Request>(json!({"op":"inputs","seq":15}))
                .unwrap()
                .command,
            Command::Inputs
        ));
    }
}
