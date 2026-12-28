//! WASAPI capture from an app process tree or one explicit recording endpoint.
use anyhow::{Context, Result, bail, ensure};
use std::{
    mem::{ManuallyDrop, size_of},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{WAIT_FAILED, WAIT_OBJECT_0},
        Media::Audio::*,
        System::{
            Com::{
                BLOB, CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize, StructuredStorage::*,
            },
            Threading::{CreateEventW, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
            Variant::VT_BLOB,
        },
    },
    core::{HRESULT, HSTRING, Interface, Owned, Ref, implement},
};

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    App(u32),
    Input(String),
}

const RATE: u32 = 48_000;
// Capture float samples so Windows' 16-bit converter cannot dither silence.
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const FORMAT: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: WAVE_FORMAT_IEEE_FLOAT,
    nChannels: 2,
    nSamplesPerSec: RATE,
    nAvgBytesPerSec: RATE * 8,
    nBlockAlign: 8,
    wBitsPerSample: 32,
    cbSize: 0,
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

// Windows calls this agile object on an MTA worker. Only a signal crosses threads.
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Completion {
    signal: mpsc::Sender<()>,
    // Keep the blob alive through activation even if Stop cancels our wait.
    _params: Arc<AUDIOCLIENT_ACTIVATION_PARAMS>,
}
impl IActivateAudioInterfaceCompletionHandler_Impl for Completion_Impl {
    fn ActivateCompleted(
        &self,
        _operation: Ref<'_, IActivateAudioInterfaceAsyncOperation>,
    ) -> windows_core::Result<()> {
        let _ = self.signal.send(());
        Ok(())
    }
}

fn activate(pid: u32, stop: &AtomicBool) -> Result<Option<IAudioClient>> {
    let params = Arc::new(AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    });
    let blob = BLOB {
        cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
        pBlobData: Arc::as_ptr(&params).cast_mut().cast(),
    };
    // PROPVARIANT::drop would CoTaskMemFree our borrowed Rust allocation.
    // Only the completion object owns the allocation, and Windows copies it.
    let variant = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 { blob },
                ..Default::default()
            }),
        },
    });
    let (signal, done) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Completion {
        signal,
        _params: params,
    }
    .into();
    let op = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*variant),
            &handler,
        )?
    };
    let start = Instant::now();
    while done.recv_timeout(Duration::from_millis(25)).is_err() {
        if stop.load(Ordering::Acquire) {
            return Ok(None);
        }
        ensure!(
            start.elapsed() < Duration::from_secs(8),
            "Windows Audio did not respond in time."
        );
    }
    let mut hr = HRESULT::default();
    let mut interface = None;
    unsafe { op.GetActivateResult(&mut hr, &mut interface)? };
    hr.ok()?;
    Ok(Some(interface.context("Missing audio interface")?.cast()?))
}

fn input_client(id: &str) -> Result<(IAudioClient, WAVEFORMATEX)> {
    ensure!(
        !id.is_empty() && !id.contains('\0'),
        "Choose an input device"
    );
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    // Resolve the saved endpoint ID on every take. Never switch to a different
    // microphone when the chosen input is unplugged or the default changes.
    let device = unsafe { devices.GetDevice(&HSTRING::from(id)) }
        .context("The selected input is unavailable. Refresh the input list.")?;
    let endpoint: IMMEndpoint = device.cast()?;
    ensure!(
        unsafe { endpoint.GetDataFlow()? == eCapture && device.GetState()? == DEVICE_STATE_ACTIVE },
        "The selected input is disconnected or disabled. Refresh the input list."
    );
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }.context(
        "Cannot access this input. Check Windows microphone permissions for desktop apps.",
    )?;
    let mix = unsafe { client.GetMixFormat()? };
    ensure!(!mix.is_null(), "Windows did not report the input format.");
    let channels = unsafe { (*mix).nChannels };
    unsafe { CoTaskMemFree(Some(mix.cast())) };
    ensure!(channels > 0, "The selected input has no audio channels.");
    let mut format = FORMAT;
    if channels == 1 {
        format.nChannels = 1;
        format.nBlockAlign = 4;
        format.nAvgBytesPerSec = RATE * 4;
    }
    Ok((client, format))
}

fn stereo_packet(out: &mut Vec<i16>, audio: &[f32], channels: u16) {
    let samples = audio.iter().map(|s| (s * 32768.).round() as i16);
    if channels == 1 {
        out.extend(samples.flat_map(|s| [s, s]));
    } else {
        out.extend(samples);
    }
}

pub fn record(
    target: Target,
    stop: &AtomicBool,
    mut ready: impl FnMut(),
    mut emit: impl FnMut(&[i16]) -> Result<()>,
) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let _apartment = Apartment;
    let event = unsafe { Owned::new(CreateEventW(None, false, false, None)?) };
    let (client, format, process) = match target {
        Target::App(pid) => {
            ensure!(pid != 0, "Choose a running app to record.");
            let process =
                unsafe {
                    Owned::new(OpenProcess(PROCESS_SYNCHRONIZE, false, pid).context(
                        "The selected app closed or is inaccessible. Refresh the app list.",
                    )?)
                };
            let Some(client) = activate(pid, stop).context(
                "Windows could not open per-app audio capture. Check Windows Audio and use Windows 11 or later."
            )? else {
                return Ok(());
            };
            (client, FORMAT, Some(process))
        }
        Target::Input(device) => {
            let (client, format) = input_client(&device)?;
            (client, format, None)
        }
    };
    let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
        | if process.is_some() {
            AUDCLNT_STREAMFLAGS_LOOPBACK
        } else {
            AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
        };
    let capture: IAudioCaptureClient = unsafe {
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                1_000_000,
                0,
                &format,
                None,
            )
            .context(if process.is_some() {
                "Could not initialize 48 kHz stereo loopback"
            } else {
                "Cannot start this input. Check Windows microphone permissions and whether another app has exclusive access."
            })?;
        client.SetEventHandle(*event)?;
        client.GetService()?
    };
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    unsafe { client.Start().context("Starting audio capture")? };
    let started = Instant::now();
    ready();
    let mut packet = Vec::with_capacity(1920);
    let mut written = 0_u64;
    let mut previous_end: Option<u64> = None;
    let mut padded = 0_u64;
    let result = (|| -> Result<()> {
        loop {
            if unsafe { WaitForSingleObject(*event, 25) } == WAIT_FAILED {
                return Err(windows_core::Error::from_win32().into());
            }
            let exited = process
                .as_ref()
                .is_some_and(|p| unsafe { WaitForSingleObject(**p, 0) == WAIT_OBJECT_0 });
            let elapsed = (started.elapsed().as_secs_f64() * RATE as f64) as u64;
            let mut received = false;
            while unsafe { capture.GetNextPacketSize()? } > 0 {
                let mut ptr = std::ptr::null_mut();
                let (mut frames, mut flags, mut position) = (0, 0, 0);
                unsafe {
                    capture.GetBuffer(
                        &mut ptr,
                        &mut frames,
                        &mut flags,
                        Some(&mut position),
                        None,
                    )?
                };
                if frames == 0 {
                    break;
                }
                packet.clear();
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || ptr.is_null() {
                    packet.resize(frames as usize * 2, 0);
                } else {
                    let samples = frames as usize * format.nChannels as usize;
                    let audio = unsafe { std::slice::from_raw_parts(ptr.cast::<f32>(), samples) };
                    stereo_packet(&mut packet, audio, format.nChannels);
                }
                // Never hold the OS buffer while running the file/UI callback.
                unsafe { capture.ReleaseBuffer(frames)? };
                if flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 == 0 {
                    if let Some(end) = previous_end {
                        let gap = position.saturating_sub(end).saturating_sub(padded);
                        let missing = gap.min(elapsed.saturating_sub(written + u64::from(frames)));
                        pad_silence(missing, &mut emit)?;
                        written += missing;
                    }
                    previous_end = Some(position.saturating_add(u64::from(frames)));
                } else {
                    previous_end = None;
                }
                padded = 0;
                emit(&packet)?;
                written += u64::from(frames);
                received = true;
                if stop.load(Ordering::Acquire) || exited {
                    break;
                }
            }
            let stopping = stop.load(Ordering::Acquire);
            // Trust the device clock whenever packets arrive. Padding out the
            // normal device latency on Stop would add silence at every splice.
            // Only backfill from wall time for an endpoint that has gone idle.
            if !received && elapsed.saturating_sub(written) > u64::from(RATE) / 10 {
                let latency = if stopping || exited {
                    0
                } else {
                    u64::from(RATE) / 10
                };
                let missing = elapsed.saturating_sub(written + latency);
                pad_silence(missing, &mut emit)?;
                written += missing;
                padded += missing;
            }
            if stopping {
                return Ok(());
            }
            if exited {
                bail!("The selected app closed. Choose a running app to record again.");
            }
        }
    })();
    let shutdown = unsafe { client.Stop() };
    if process.is_none() {
        result
            .context("Input recording stopped. Check the connection and refresh the input list.")?;
    } else {
        result?;
    }
    shutdown?;
    Ok(())
}

fn pad_silence(mut frames: u64, emit: &mut impl FnMut(&[i16]) -> Result<()>) -> Result<()> {
    const ZERO: [i16; 960] = [0; 960];
    ensure!(
        frames <= u64::from(RATE) * 5,
        "Capture was interrupted for over five seconds."
    );
    while frames > 0 {
        let n = frames.min(480);
        emit(&ZERO[..n as usize * 2])?;
        frames -= n;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_is_centered_and_stereo_is_preserved() {
        let mut out = Vec::new();
        stereo_packet(&mut out, &[-1.0, 0.25, 1.0], 1);
        assert_eq!(out, [-32768, -32768, 8192, 8192, 32767, 32767]);
        out.clear();
        stereo_packet(&mut out, &[0.5, -0.25, 0., 1.5], 2);
        assert_eq!(out, [16384, -8192, 0, 32767]);
    }

    #[test]
    #[ignore = "requires a Windows recording endpoint. Initializes the device without starting it"]
    fn prepare_input_without_starting() -> Result<()> {
        let devices = crate::inputs::list()?;
        let input = devices.first().context("No active recording devices")?;
        // Pre-cancel the take to exercise WASAPI negotiation and GetService,
        // exiting before Start. Never read or store microphone samples.
        let stop = AtomicBool::new(true);
        record(
            Target::Input(input.device.clone()),
            &stop,
            || panic!("pre-cancelled capture unexpectedly started"),
            |_| panic!("pre-cancelled capture unexpectedly read audio"),
        )?;
        let absent = record(
            Target::Input("AcousticKitty-invalid-endpoint".into()),
            &stop,
            || panic!("no fallback"),
            |_| panic!("no fallback"),
        );
        assert!(absent.is_err());
        Ok(())
    }

    // Explicit hardware check. The isolated test process itself is silent.
    #[test]
    #[ignore = "needs Windows process loopback and a running Windows Audio service"]
    fn idle_process_loopback() -> Result<()> {
        for _ in 0..2 {
            let stop = AtomicBool::new(false);
            let mut start = None;
            let mut frames = 0;
            record(
                Target::App(std::process::id()),
                &stop,
                || start = Some(Instant::now()),
                |samples| {
                    assert!(samples.len().is_multiple_of(2));
                    assert!(samples.iter().all(|&s| s == 0));
                    frames += samples.len() / 2;
                    if frames >= RATE as usize / 2 {
                        stop.store(true, Ordering::Release);
                    }
                    Ok(())
                },
            )?;
            let expected = start.unwrap().elapsed().as_secs_f64() * f64::from(RATE);
            assert!((frames as f64 - expected).abs() < f64::from(RATE) / 10.);
        }
        Ok(())
    }
}
