# AnyRec

Screen recorder and studio for Windows (Tauri + Rust backend, plain JS UI). See `docs/history/SPEC.md` for the product spec and research.

- **Recorder dock** — floating, draggable, pinnable toolbar outside the app (Alt+R). Screen / Window / Region / Camera-only,
  on-desktop selector overlay, camera card, presets, full recording settings, pause / restart / discard / mute / draw.
- **Library + editor** — real previews, search, favourites, multi-select; video editor (split, trim, speed, volume, MP4 / GIF / MP3
  export) and image annotator.
- Needs FFmpeg (installed to `%LOCALAPPDATA%\AnyRec\bin` or on PATH).

## Run
```
npm install
npm run tauri dev
```
