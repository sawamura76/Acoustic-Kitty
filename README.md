# <img src="docs/icon.svg" width="32" alt=""> ACOUSTIC KITTY

**Record one Windows app or audio input, then edit the take on a stereo waveform.**

Capture a sound from a running app, append a microphone take, and cut both on the same timeline. ACOUSTIC KITTY saves the original audio and edit history together so you can reopen the project on another computer.

![ACOUSTIC KITTY showing three stereo clips with a 2.8-second selection in the Harbor Horn clip](docs/splicedeck-editor.jpg)

**Version 1.8.0** · Windows 11 x64 · 48 kHz stereo capture

[User guide](docs/USER-GUIDE.md) · [Keyboard shortcuts](docs/USER-GUIDE.md#shortcuts) · [Build from source](docs/BUILD.md) · [Project format](docs/PROJECT-FORMAT.md) · [Release notes](CHANGELOG.md)

## Get started

[Download Acoustic-Kitty-Windows.zip](https://github.com/sawamura76/Acoustic-Kitty/releases/latest/download/Acoustic-Kitty-Windows.zip), extract it and open **AcousticKitty.exe**. The app uses the Microsoft Edge WebView2 Runtime and Windows Audio. If you downloaded the source code, follow the [build instructions](docs/BUILD.md).

**Upgrading from SpliceDeck?** Open your existing `.sdeck` projects directly. Your saved undo and redo history carries over, and the app reads your previous settings.

1. Choose **App** for a running program or **Input** for a microphone, line input or USB interface.
2. Hold **Test levels** and check the left and right meters. Release to stop monitoring.
3. Press **Record**, then **Stop**. Use **Append** for the next take, even if you switch sources.
4. Press **Space** to listen. Tap **C** or **S** to split as you listen. Hold **Shift** and drag a cut to adjust the join.
5. Save a **.sdeck** project to keep editing, or export the timeline or a selection as **WAV**, **MP3** or **FLAC**.

The default 48 kHz, 16-bit stereo WAV export works out of the box. For MP3, FLAC and other WAV profiles, place `ffmpeg.exe` beside the app or install it on PATH.

## Capture one sound automatically

Click **Auto Record**. The app waits for sound, starts on the first peak that reaches your threshold, then stops after a quiet interval and switches itself off. Each click captures one clip.

In **Settings**, adjust **Audio threshold**, **Auto Stop after** and the two **Leave silence** values. For example, set the wait to **2 s**, **Start** to **0.050 s** and **End** to **0.250 s**. A short pause stays in the recording. A longer pause ends it, leaving up to 50 ms before the first sound and 250 ms after the last. Drag either edge outward to restore audio from the original take.

## Edit and audition

| Action | How it works |
| --- | --- |
| Find a cut | Zoom with the wheel. Orange lines mark joins in the overview. Press **F** to fit the timeline. |
| Remove a section | Drag a selection and use **Ripple cut** to close the gap. **Trim** keeps the selection instead. |
| Roll a join | Shift-drag a cut to extend one clip while shortening its neighbor by the same amount. |
| Listen slowly | Set the **Speed** knob from 0.25× to 2×. Double-click to reset. Exports keep their original speed and pitch. |
| Align playback | If the line leads the sound on wireless headphones, follow the [Bluetooth delay check](docs/USER-GUIDE.md#check-bluetooth-playback-delay). |
| Resume an edit | Reopen the project with the playhead, selection, zoom and up to 120 undo and redo steps intact. |

## Before sharing

ACOUSTIC KITTY records one source at a time. App capture includes child processes, so other tabs in a browser can be audible. Use **Test levels** and mute unrelated tabs first.

**Project files include original audio**, including trimmed sections and takes recoverable from history. To share just the finished sound, export the intended range and listen to that file before sending it.

The editor opens `.sdeck` projects and 48 kHz, 16-bit stereo PCM WAV files. For other export profiles, keep the project for future changes.

## Feedback

Created by Brian Westgate. Open **Settings** to check the installed version, view **Credits** or return to this repository with **GitHub**.

Use [GitHub Issues](https://github.com/sawamura76/Acoustic-Kitty/issues) to report a problem. Include the app version, Windows version, source type and steps to reproduce it. For playback timing, include the output type, playback speed and delay setting. A short description or a synthetic test case usually suffices. Keep private recordings and projects out of public issues.
