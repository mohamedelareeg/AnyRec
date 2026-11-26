# Studio

[Documentation](../README.md) · Next: [AI Studio](05-ai-studio.md)

Studio builds a finished video from your recordings and other media.

![Studio](../images/studio.png)

| Area | Use |
|---|---|
| Left panel | Media, Text, Elements, Captions, Animate, Looks |
| Centre | Preview and playback |
| Right panel | Layout, colour, audio and animation of the selected clip |
| Bottom | Video and audio tracks, split, markers, zoom |
| Top bar | Output format and frame rate, mixer, render queue, export |

## Typical flow
```mermaid
flowchart LR
  N["New project or<br/>Edit in Studio"] --> I["Import media"]
  I --> T["Arrange on tracks"]
  T --> S["Add text, captions,<br/>transitions, looks"]
  S --> A["Balance audio<br/>in the mixer"]
  A --> E["Export"]
```

Profiles supply your logo, colours and social handles to titles and overlays: **Settings → Profiles & brand**.

![Profiles](../images/settings-profiles.png)
