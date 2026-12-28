# ACOUSTIC KITTY user guide

[Overview](../README.md) · [Build and test](BUILD.md) · [Project format](PROJECT-FORMAT.md)

An app and audio input recorder with a stereo waveform editor for Windows 11 x64. Extract **Acoustic-Kitty-Windows.zip** and double-click **AcousticKitty.exe**. The interface is built into the executable. It uses the Microsoft Edge WebView2 Runtime and the Windows Audio service.

## Upgrading from SpliceDeck

Use **Open** to load your existing `.sdeck` projects, including saved undo and redo history. You can leave the files where they are.

Until you save settings in ACOUSTIC KITTY, the app reads `%LOCALAPPDATA%\SpliceDeck\settings.json` if available. **Save settings** writes to `%LOCALAPPDATA%\AcousticKitty\settings.json` and leaves the old file intact. If you kept `ffmpeg.exe` beside the old app, copy it beside `AcousticKitty.exe` to keep the same export options.

## Find the project and credits

Open the **Settings** gear in the upper right. The footer shows the installed version and creator, Brian Westgate. Choose **GitHub** to open the [ACOUSTIC KITTY repository](https://github.com/sawamura76/Acoustic-Kitty) in your default browser. If Windows cannot launch it, copy the address shown in the footer.

Choose **Credits** to see the tools behind ACOUSTIC KITTY, even offline. Press **Esc** or click the close button to return to Settings. Neither action saves or discards your pending changes.

## Choose your source

Use **App** or **Input** above the source picker. ACOUSTIC KITTY remembers one selection for each mode while the window is open. The refresh button updates the current list.

- **App** captures a running application and its child processes. Search by name, window title or process ID. Apps with an active audio session appear first. Browsers can include several tabs and windows. For a single tab, silence the others or use a separate browser process.
- **Input** lists available Windows recording devices, including microphones, line inputs and USB interfaces. The Windows default is marked. Choose the specific device you want. Opening the picker does not start recording. Mono inputs are centered on both channels.

**Check levels before recording.** Select an app or input, then hold **Test levels** while the source produces sound. Watch the L and R meters and adjust the source volume if needed. Release to stop testing. You can also focus the button with **Tab** and hold **Space** or **Enter**. Testing creates no recording and leaves your timeline untouched.

## Record one clip automatically

1. Select an app or input. Hold **Test levels** while the source is quiet. Set **Audio threshold** in **Settings** above the background noise but below the softest sound you want to record. The default is -48 dBFS, adjustable from -90 to -12 dBFS.
2. In **Settings**, choose how long to wait under **Auto Stop after**. Under **Leave silence**, choose **Start** and **End** separately. Click **Save settings**.
3. Click **Auto Record** to the right of **Record**. Its switch stays lit while waiting and recording. Sound reaching the threshold on either channel starts a clip.
4. When both channels stay below the threshold for the full interval, ACOUSTIC KITTY trims the end of the clip and switches Auto Record off. Shorter pauses inside the clip stay intact. Click **Auto Record** again to capture another clip. Each take appends to the timeline and can be undone separately.
5. To cancel while waiting, click **Auto Record** again or press **Esc**. To finish early while recording, click **Stop**, click **Auto Record** again or press **Esc**. Stopping early keeps the entire ending. The start trim still applies.

### Silence settings

| Setting | Default | Range | What it controls |
| --- | --- | --- | --- |
| Audio threshold | -48 dB | -90 to -12 dBFS | A peak on either channel starts the take or resets the silence timer. |
| Auto Stop after | 2 s | 0.1 to 300 s | Both channels must stay below the threshold for this long to finish. |
| Leave silence, Start | 0 s | 0 to 10 s | Keep up to this much audio before the first threshold crossing. |
| Leave silence, End | 0 s | 0 to the Auto Stop interval | Keep this much audio after the last crossing. |

Start and End accept thousandths of a second. For a spoken cue, try **Start 0.050**, **End 0.250** and **Auto Stop after 2**. You get up to 50 ms before the first word and 250 ms after the last. A one-second pause between words stays intact.

Both trims are reversible. The recorder buffers up to 200 ms before the triggering packet or more if you request a longer start. The original take also includes the quiet part of the triggering packet and the full stop interval. Drag either grip on the clip's title strip outward to recover available audio, even after reopening a project. If sound starts immediately, ACOUSTIC KITTY uses what it captured without adding artificial silence.

If a word starts too abruptly, increase **Start** or lower the threshold. If background noise starts takes too early or prevents stopping, check **Test levels** and raise the threshold.

ACOUSTIC KITTY remembers the threshold, stop interval and both silence settings between launches. Auto Record starts off whenever you launch the app.

## Record a take manually

1. Select a source. Manual recording continues through silence until you stop it.
2. Press **Record**. Start playback in your source app or send audio to your selected input. Watch the L and R meters and the waveform. ACOUSTIC KITTY preserves silent sections.
3. Press **Stop**. The playhead goes to the start of the new take. Press **Space** to listen.
4. Press **Append** to add another take at the end. You can switch sources between takes. For example, record an app, stop, choose **Input**, select your mic and press **Append** for a voice note. Existing edits stay intact regardless of the playhead or selection. **Ctrl+Z** removes the last take.

ACOUSTIC KITTY captures one source at a time. If a device disconnects, refresh and select it again. The recorder won't switch to another input automatically. For silent inputs, check the device's mute switch and levels, then check that Windows allows desktop apps to access the microphone. For silent apps, start playback, refresh and check for a separate player process. Some protected or exclusive audio streams may be unavailable.

## Edit the waveform

- Click to seek. Drag to select a time range. Drag a selection boundary to adjust it, or double-click to select a whole clip.
- Use the mouse wheel to zoom around the pointer. Orange lines in the mini timeline below the waveform show every cut and clip boundary, including those outside the zoomed view. Drag the highlighted area to pan. Press **F** to fit the timeline.
- **Split** creates a cut at the playhead. **Ripple cut** removes the selection and closes the gap. **Trim** keeps only the selection.
- To shorten one clip, drag the small grip at either end of its colored title strip inward. Drag it outward to restore trimmed audio.
- Move the pointer over a cut until it becomes a horizontal double arrow. **Hold Shift and drag** the line to move the cut. One clip grows as the other shrinks, keeping the total duration fixed. You can move a cut made with **Split** immediately. At a join between two separate recordings, the growing clip needs unused audio at that edge. **Roll** still lets you move cuts without holding Shift.
- For example, append a second take, then drag the right grip of the first clip left by about a second. Turn on **Roll** and drag the join right to bring back part of that second while removing the same amount from the start of the second clip.
- **Space** plays a selection or starts at the playhead. Turn on the loop button to repeat. **Esc** clears the selection or cancels a drag.

## Split during playback

Click **Split** or tap **C** or **S** to split at the playhead. The same command works while stopped or playing. Press **Space** to play and split as you listen. Audio keeps playing, and both sides of each cut stay on the timeline. Pause or stop to undo individual cuts. To remove the section between two cuts, double-click that clip and use **Ripple cut**.

For more precise cuts, drag the **Speed** knob down to slow playback or up to speed it up. You can also scroll over it or focus it and use the arrow keys. Speed ranges from 0.25× to 2× in steps of 0.05×. Click the reset arrow or double-click the knob to return to 1×. Pitch follows the speed during preview. Recordings and exports keep their original speed and pitch.

The playhead follows the Windows output device clock. At high zoom ACOUSTIC KITTY loads detailed peaks ahead of the playhead as the view scrolls. Pausing holds the displayed frame for the next split or resume.

### Check Bluetooth playback delay

1. Set playback speed to **1x** and **Extra playhead delay** to **0 ms**.
2. Record a few sharp sounds such as hand claps with a quiet space between them. Zoom in and loop that section. Compare the same recording on wired and Bluetooth outputs if possible.
3. If the line crosses each peak before you hear it, stop playback and open **Settings**. Increase **Extra playhead delay** by 25 ms, save and listen again. Fine-tune in 5 ms steps.
4. Reduce the delay if the line falls behind. The range is 0 to 500 ms. Check it when switching back to wired audio because this setting applies to all output devices.

The adjustment changes the displayed frame and where a live split lands. It leaves the recording, playback stream and exported timing unchanged.

## Save your work

**Save project** creates a self-contained `.sdeck` file with your timeline and up to 120 edits across Undo and Redo. Reopen it to pick up at the same playhead, selection and zoom. Use **Ctrl+Z** to undo and **Ctrl+Y** to redo, even after restarting the app. Starting a new edit after undo clears the redo stack as usual.

ACOUSTIC KITTY stores each original take once, including deleted recordings that can be recovered from the history. You can save an empty timeline when Undo or Redo can bring audio back. Projects may be larger if earlier edits contain long takes. Share an exported audio file when you want someone to hear only the finished edit.

Projects created before history support open with empty history. Edits you make in version 1.1 and later are saved from then on. The clipboard remains temporary.

Recordings are local. Allow about 660 MiB of temporary disk space per hour of original audio plus space for the saved file. Unsaved takes are temporary and are released on New, Open or exit. Save projects regularly.

## Export audio

1. Choose **Timeline** for the complete edit or highlight a range and choose **Selection**. This toggle affects only export. Playback and project saves work the same in either mode.
2. Use the arrow beside **Export** to choose **WAV**, **MP3** or **FLAC**.
3. Click the main **Export** button or press **Ctrl+E**, then choose a filename.

Open the **Settings** gear to set each format's sample rate (44.1 or 48 kHz), channels (mono or stereo) and encoding. Click **Save settings** to keep your choices in `%LOCALAPPDATA%\AcousticKitty\settings.json`.

| Format | Encoding |
| --- | --- |
| WAV | 16, 24 or 32-bit PCM. The 4 GB limit allows about 6 hours 13 minutes at 48 kHz, 16-bit stereo. |
| MP3 | Constant bitrate from 96 to 320 kbps. Higher bitrates produce larger files. |
| FLAC | Lossless 16-bit audio. Higher compression levels take longer and may reduce file size. |

ACOUSTIC KITTY writes the default **48 kHz, 16-bit stereo WAV** directly. All other exports require `ffmpeg.exe` beside `AcousticKitty.exe` or on the Windows PATH. Restart ACOUSTIC KITTY after changing PATH.

**Open** accepts `.sdeck` projects and 48 kHz, 16-bit stereo PCM WAV files. A reopened WAV starts as one clip. For MP3, FLAC or other WAV settings, keep the `.sdeck` project for future edits.

## Shortcuts

| Action | Keys |
| --- | --- |
| Record, append or stop recording | Ctrl+R |
| Play or pause | Space |
| Split at the playhead while stopped or playing | C or S |
| Reset speed to 1× | Double-click the speed knob |
| Stop | K |
| Toggle loop | L |
| Jump to start or end | Home or End |
| Step 100 ms or 1 ms | Arrow keys or Shift+Arrow keys |
| Trim or roll | T or R |
| Move a cut | Shift + drag the cut line |
| Ripple delete | Delete or Backspace |
| Cut, copy or paste within the timeline | Ctrl+X, Ctrl+C or Ctrl+V |
| Select all | Ctrl+A |
| Undo or redo | Ctrl+Z or Ctrl+Y |
| Zoom or fit | +, − or F |
| New, open or save project | Ctrl+N, Ctrl+O or Ctrl+S |
| Export chosen range and format | Ctrl+E |
| Show shortcuts | ? |

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| The selected app is silent | Start playback, refresh the list and check for a separate player process or an exclusive stream. |
| A microphone is missing | Check Windows recording devices and microphone access for desktop apps, then refresh the Input list. |
| The wrong browser tab is audible | Mute other tabs or use a separate browser process. |
| Auto Record ends mid-sentence | Increase **Auto Stop after**. If quiet words fall below the threshold, lower it. |
| A roll won't move | The growing clip needs unused audio on that side. Trim its edge inward first. |
| Export is unavailable | Highlight a range in Selection mode, or choose Timeline. |
| A project is larger than the edit | It includes full takes referenced by the edit or undo history. See [Project format](PROJECT-FORMAT.md). |
