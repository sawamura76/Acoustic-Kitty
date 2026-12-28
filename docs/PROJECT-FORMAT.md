# ACOUSTIC KITTY project format

[Overview](../README.md) · [User guide](USER-GUIDE.md) · [Build and test](BUILD.md)

A `.sdeck` project stores an edit and the source audio needed to reconstruct it. It does not depend on the original app, recording device or imported WAV path. **Projects can include private audio outside the audible edit.** Share an exported selection or timeline when someone only needs the finished sound.

ACOUSTIC KITTY uses the same `.sdeck` format as SpliceDeck. Open existing projects directly to resume editing with their saved history.

## File layout

| Offset in bytes | Size | Contents |
| --- | --- | --- |
| 0 | 8 | ASCII signature `SDECK001` |
| 8 | 4 | Unsigned little-endian byte length of the JSON manifest |
| 12 | Variable | UTF-8 JSON manifest, up to 8 MiB |
| Immediately after the manifest | Variable | Original PCM for each entry in the manifest's `takes` array, in array order |

Each stereo frame contains a signed 16-bit little-endian left sample followed by a signed 16-bit little-endian right sample. The sample rate is 48,000 frames per second. A take occupies exactly `frames × 4` bytes. Each complete take is written once even when it appears in many clips or undo states. One hour of source audio occupies about 659 MiB.

## Manifest

- **takes** contains each referenced take's numeric `id`, source `name` and total `frames`. A source name may identify an application, device or imported recording.
- **clips** orders the audible pieces. Each clip uses a take ID, an inclusive start frame `a` and an exclusive end frame `b`. The length is `b - a`. Clips play consecutively without implicit gaps.
- **history.current** stores the playhead `cursor`, selection boundaries `a` and `b`, and the view's first frame `begin` and length `span`. A zero span fits the timeline. These positions refer to the assembled timeline.
- **history.undo** and **history.redo** contain up to 120 snapshots combined. Each snapshot stores its own clip list and view fields. A missing history field loads with a default view and empty history.

For example, a clip with `{"id":1,"a":4800,"b":52800}` plays one second beginning 100 ms into take 1. Extending its left edge to frame 0 restores those first 100 ms. The stored PCM stays unchanged.

## What travels with a project

Both automatic and manual trims change clip boundaries. The file retains captured pre-trigger audio and trailing silence, as well as any takes referenced only by undo or redo. It cannot recover sound from before the recorder began listening or beyond the buffered lead-in.

Playback speed, the temporary clipboard and the selected capture source are session controls. Export profiles, audio threshold, silence timing and playhead compensation live separately in `%LOCALAPPDATA%\AcousticKitty\settings.json`. The app rebuilds the waveform from the original PCM when it opens a project.
