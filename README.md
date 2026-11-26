<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="AnyRec icon">

# AnyRec

**Screen recorder, video editor and AI-assisted studio for Windows.**

[![CI](https://github.com/mohamedelareeg/AnyRec/actions/workflows/ci.yml/badge.svg)](https://github.com/mohamedelareeg/AnyRec/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/mohamedelareeg/AnyRec)](https://github.com/mohamedelareeg/AnyRec/releases/latest)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4)
![Built with](https://img.shields.io/badge/built%20with-Tauri%202%20%2B%20Rust-orange)

[**Download**](https://github.com/mohamedelareeg/AnyRec/releases/latest) · [**User guide**](docs/README.md) · [**Architecture**](docs/development/architecture.md) · [**Changelog**](CHANGELOG.md)

<img src="docs/images/home.png" alt="AnyRec home screen">

</div>

## What it does

| | |
|---|---|
| **Record** | Screen, window, region or camera, with microphone, system sound, camera card, overlays and live effects |
| **Edit** | Split, trim, speed and volume; export MP4, GIF or MP3; annotate screenshots |
| **Produce** | Multi-track Studio timeline with text, elements, captions, animation, colour and transitions |
| **Create with AI** | AI Studio agent that works with hosted or local models, edits files in a folder you choose, and asks before acting |
| **Automate** | Tasks, schedules, notifications, rules, skills, agents, plugin packs and MCP servers |

The interface is available in **English** and **Arabic** (right-to-left).

## Tour

![The main areas of AnyRec](docs/media/01-tour.gif)

**[See every feature in motion](docs/gallery.md)** · [Tour video](docs/media/anyrec-tour.mp4) · [Test report](docs/development/testing.md)

| Studio | Workspace editor |
|---|---|
| ![Studio](docs/media/06-studio.gif) | ![Editor](docs/media/07-workspace-editor.gif) |

### The recorder dock
A floating toolbar that stays outside the app. Open it with <kbd>Alt</kbd>+<kbd>R</kbd>.

<img src="docs/images/recorder-dock.png" alt="Recorder dock">

### Library and editors
| Library | Video editor |
|---|---|
| ![Library](docs/images/library.png) | ![Video editor](docs/images/video-editor.png) |

| Screenshot annotator | Studio timeline |
|---|---|
| ![Image editor](docs/images/image-editor.png) | ![Studio](docs/images/studio.png) |

### AI Studio
| Chat | Workspace editor |
|---|---|
| ![AI Studio](docs/images/ai-studio.png) | ![Workspace editor](docs/images/ai-studio-editor.png) |

### Control and settings
| AI models | Capabilities |
|---|---|
| ![AI models](docs/images/settings-models.png) | ![Capabilities](docs/images/settings-caps.png) |

| Permissions and spend caps | Arabic interface |
|---|---|
| ![AI control](docs/images/settings-aicore.png) | ![Arabic home](docs/images/home-arabic.png) |

## Download and install

Get the files from the [latest release](https://github.com/mohamedelareeg/AnyRec/releases/latest).

| File | Use it when |
|---|---|
| `AnyRec-<version>-x64-setup.exe` | You want a normal installation with a Start menu entry and an uninstaller |
| `AnyRec-<version>-x64-portable.zip` | You want to unzip and run, without installing |
| `SHA256SUMS.txt` | You want to verify a download |

Requirements: Windows 10 or 11 (64-bit) and the Microsoft Edge WebView2 runtime (included in Windows 11). FFmpeg is bundled.

> The files are not code-signed yet, so Windows SmartScreen may show a warning. See the [installation guide](docs/guide/01-install.md).

## Quick start

```mermaid
flowchart LR
  A["Press Alt+R"] --> B["Choose screen, window,<br/>region or camera"]
  B --> C["Record<br/>Alt+Q pauses"]
  C --> D["Stop<br/>Alt+S"]
  D --> E["Trim in the editor<br/>or build in Studio"]
  E --> F["Export MP4 / GIF / MP3"]
```

## How it is built

```mermaid
flowchart TB
  subgraph UI["Web UI (vanilla JavaScript, Vite)"]
    V["Home · Library · Editors<br/>Studio · AI Studio · Settings"]
    D["Recorder dock and overlay windows"]
  end
  subgraph CORE["Rust core (Tauri 2)"]
    REC["Capture: WGC, DXGI, GDI<br/>audio: WASAPI"]
    MED["Media and Studio render"]
    AI["AI layer: tools, permissions,<br/>audit, workflows, agents"]
    DB[("SQLite")]
  end
  FF["FFmpeg"]
  P["Model providers<br/>hosted or local"]
  MCP["MCP servers and clients"]
  UI <-->|commands and events| CORE
  REC --> FF
  MED --> FF
  AI --> DB
  AI --> P
  AI <--> MCP
```

## Project status

AnyRec is at version 0.x. Honest status per feature is kept in the [capability matrix](docs/anyrec/CAPABILITIES.md). In short:

- Recording, editing and Studio export are used and tested in the real app.
- AI features are tested against **test doubles and local stand-ins only**. No real model provider has been exercised yet.
- Image, video and music generation, and posting to social platforms, are **not connected**; the app says so instead of faking results.

## Build from source

Requirements: Node.js 22, Rust (stable, MSVC toolchain), PowerShell 7.

```powershell
npm ci
```

```powershell
pwsh scripts/get-ffmpeg.ps1
```

```powershell
npx tauri dev
```

More in [Building and testing](docs/development/building.md). Releases are automated: see [Releasing](docs/development/releasing.md).

## Privacy and safety

- Recordings stay on your PC in `Videos\AnyRec`. AnyRec has no account and no AnyRec server.
- API keys are stored in the Windows Credential Manager and sent only to their own provider.
- When you use a hosted model, the text and file contents the agent reads are sent to that provider.
- Agent actions pass through permission modes, spend caps, an audit log and an emergency stop.

See [SECURITY.md](SECURITY.md).

## Licence

© 2026 Mohamed El Sayed. All rights reserved. The source is published for viewing; see [COPYRIGHT.txt](COPYRIGHT.txt). Bundled third-party software keeps its own licence: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

**Author:** [Mohamed El Sayed](https://github.com/mohamedelareeg)
