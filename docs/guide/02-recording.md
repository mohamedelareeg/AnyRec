# Record

[Documentation](../README.md) · Next: [Library and editors](03-library-and-editors.md)

![Home](../images/home.png)

## Open the recorder
Press <kbd>Alt</kbd>+<kbd>R</kbd> anywhere, or choose **Record** in the side menu. The dock floats above other apps; you can drag it and pin it. AnyRec's own windows are kept out of the recording.

![Recorder dock](../images/recorder-dock.png)

| Part of the dock | What it does |
|---|---|
| Screen · Window · Region · Camera | What to capture |
| Display box | Which monitor, and its size |
| Mic · System | Microphone and computer sound; the arrow picks the device |
| Camera | Shows the camera card on your recording |
| Effects | Pointer highlight, click ripple, zoom and focus. All are **off** by default |
| Presets | Ready-made setups |
| Camera icon | Takes a screenshot |

## Make a recording
```mermaid
stateDiagram-v2
  [*] --> Ready: Alt+R
  Ready --> Countdown: Record
  Countdown --> Recording
  Recording --> Paused: Alt+Q
  Paused --> Recording: Alt+Q
  Recording --> Saved: Alt+S
  Saved --> [*]: editor, Studio or library
```

While recording you can also pause, restart, discard, mute and draw on the screen.

## Presets
Tutorial, Course lecture, Software demo, Gameplay, Quick share, Vertical 9:16, Meeting / call, Presenter only, Podcast / interview, Webinar / live class, Bug report, Product demo 4K, Low-end PC, Streamer highlights, Social square 1:1, Step-by-step guide, Auto-zoom explainer, Music / audio capture, Code / design review, Selfie message.

## Live montage
During a recording, <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>1…9</kbd> fires a prepared pad: effects, a large callout, a counter and a marker. Effects appear in the recorded video.

## Quality settings
**Settings → Recording** sets the defaults: quality, frame rate, output height, encoder (hardware encoders are detected), countdown, automatic stop, file names and what happens afterwards.

![Recording settings](../images/settings-rec.png)

## If something goes wrong
After a crash, AnyRec offers to recover an unfinished recording the next time it starts.
