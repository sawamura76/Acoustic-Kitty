# Build and test ACOUSTIC KITTY

[Overview](../README.md) · [User guide](USER-GUIDE.md) · [Project format](PROJECT-FORMAT.md)

## Requirements

- Windows 11 x64 with Windows Audio and Microsoft Edge WebView2 Runtime.
- Current stable Rust for the x64 MSVC target with Cargo, rustfmt and Clippy.
- Visual Studio Build Tools with Desktop development with C++ and a Windows SDK.
- Node.js with the built-in test runner for editor tests. The interface has no npm installation step.
- Optional FFmpeg and FFprobe on PATH for encoder tests. To export MP3, use a build with libmp3lame.

## Build

Build the `acoustic-kitty` package from the directory containing `Cargo.toml`. That is the repository root in a checkout and the `source` directory in the Windows ZIP.

```powershell
cargo build --locked --release
.\target\release\AcousticKitty.exe
```

Keep `icon.ico` beside `build.rs` when building. The executable embeds the HTML, CSS, JavaScript and icon. It can run outside the source directory. For MP3, FLAC or non-default WAV, place `ffmpeg.exe` beside the executable or in an absolute directory on PATH. ACOUSTIC KITTY uses the adjacent executable first.

### Prepare a build for sharing

Rust can include absolute dependency paths in error messages inside a release executable. To remove the local Windows profile and checkout paths, run this in a fresh PowerShell window from the directory containing `Cargo.toml`. The flags apply only in that window. The first build with these flags recompiles dependencies.

```powershell
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$env:USERPROFILE=profile"
    "--remap-path-prefix=$((Get-Location).Path)=AcousticKitty"
) -join [char]31
cargo build --locked --release
```

If you keep Cargo's registry outside your Windows profile, add a mapping for that directory as well. Use the resulting `target\release\AcousticKitty.exe` for `Acoustic-Kitty-Windows.zip`. Include the README, release notes and `docs` at the top level. Put the Cargo files, `icon.ico`, `build.rs`, `src`, `ui` and `tests` under `source`. Leave out local settings, audio, projects and the rest of `target`.

## Test

```powershell
cargo fmt --all --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
node --test tests/*.test.cjs
```

To include the optional Windows audio and encoder checks, make sure an output and input are available and FFmpeg and FFprobe are on PATH.

```powershell
cargo test --locked --release -- --include-ignored --test-threads=1
```

The input test initializes the device and cancels before recording. The output tests use silence. The editor tests run the application scripts against a simulated window and synthetic capture messages.

## Source map

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | Window, embedded interface, saved settings, commands and worker coordination |
| `src/sources.rs`, `src/inputs.rs` | Running apps and Windows recording devices |
| `src/capture.rs`, `src/trigger.rs` | Audio packets, input meters, pre-trigger buffer and silence timer |
| `src/audio.rs` | Source takes, timeline rendering, waveform detail, WAV and project files |
| `src/playback.rs` | Windows audio output clock, speed changes and resampling |
| `src/encoders.rs` | Format validation and local FFmpeg exports |
| `ui/` | Waveform editor, interaction logic and visual styles |
| `tests/` | Node.js editor and interaction tests |

## Manual checks before distribution

1. Select a test source, hold **Test levels** and release. Verify that the timeline stays empty.
2. Set Start to 0.025 s, End to 0.050 s and Auto Stop to 0.3 s. Record a single short sound following a quiet lead-in. Confirm a single take and an idle transport.
3. Save, reopen, extend both trimmed edges and undo. Confirm the full source is still available.
4. Play a selection at 0.5× and 2×. Split, pause and resume. Check the zoomed waveform, then try the [Bluetooth timing check](USER-GUIDE.md#check-bluetooth-playback-delay).
5. Export a selection and the whole timeline. Check the duration and channel count of each file.
