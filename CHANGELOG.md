# ACOUSTIC KITTY release notes

[Overview](README.md) · [User guide](docs/USER-GUIDE.md)

## 1.8.0

- SpliceDeck is now **ACOUSTIC KITTY**. Look for the black cat on a red tile and launch `AcousticKitty.exe`.
- Existing `.sdeck` projects open with their original audio and saved undo and redo history.
- The app reads your SpliceDeck settings until you save preferences in ACOUSTIC KITTY. The old settings file stays intact.
- Clip names keep their first characters when the waveform redraws after an edit, undo or redo.

## 1.7.1

- The bottom of **Settings** shows the installed version and “Created by Brian Westgate.”
- **GitHub** opens the SpliceDeck repository in your default browser. **Credits** opens in the app and works offline.
- The footer and save controls stay visible in smaller windows. Opening either link keeps pending settings intact.

## 1.7.0

- **Auto Record** trims quiet audio before the first threshold crossing on either channel. Set **Leave silence** > **Start** and **End** independently in seconds.
- Start defaults to 0 and can keep up to 10 seconds of available lead-in. End defaults to 0 and can keep up to the Auto Stop interval.
- The timeline and export use the trimmed edges. Projects retain the original captured audio for restoring either side.
- Stopping an automatic take early preserves its full ending. Manual Record and Append keep both ends intact.
- Existing projects use the same file format. Existing settings keep their threshold, stop interval, end padding and export profiles.
- The settings panel and guide now include a Bluetooth playhead timing check.

## 1.6.0

- Combined automatic start and stop in a single switch that captures one clip per activation.
- Added reversible end trimming and adjustable trailing silence.
- Improved waveform detail while scrolling during playback. Pause and live splits follow the displayed playhead, including output delay compensation.

## Earlier versions

- Added app and input capture, hold-to-test meters, appended takes and sound-triggered recording.
- Added real-time splits, playback speed control, rolling edits and cut markers in the timeline overview.
- Added self-contained projects with saved undo and redo history and configurable WAV, MP3 and FLAC export.
