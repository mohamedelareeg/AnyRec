# Architecture

[Documentation](../README.md)

AnyRec is one desktop process: a Rust core with web views for the interface. There is no server.

## Processes and windows
```mermaid
flowchart TB
  subgraph APP["anyrec.exe"]
    CORE["Rust core"]
    M["Main window<br/>index.html"]
    DK["Recorder dock<br/>dock.html"]
    OV["Overlay, effects, drawing and camera windows"]
  end
  M & DK & OV <-->|Tauri commands and events| CORE
  CORE --> FF["ffmpeg.exe"]
  EXT["anyrec-mcp.exe<br/>MCP server"] --> DB[("anyrec.db")]
  CORE --> DB
```

## Recording pipeline
```mermaid
flowchart LR
  S["Screen or window"] --> C["Windows Graphics Capture<br/>fallback: DXGI, GDI"]
  C --> FX["Effects and overlays"]
  FX --> EN["FFmpeg<br/>QSV · NVENC · AMF · x264"]
  A["Microphone and system sound"] --> W["Audio tracks"]
  EN --> MUX["Mux"]
  W --> MUX
  MUX --> V["Videos\AnyRec\*.mp4<br/>+ performance data"]
```

## AI layer
Every action the agent takes goes through one tool registry.

```mermaid
flowchart LR
  AG["Agent loop"] --> LLM["Model adapters<br/>Anthropic and OpenAI-compatible"]
  AG --> T["tools::call"]
  EXT["MCP client"] --> T
  AUTO["Automations and tasks"] --> T
  T --> H["Hooks and rules"] --> P["Permission engine<br/>mode, approval, spend caps, stop"]
  P --> X["Tool"]
  P --> AU[("Audit log")]
```

Principles:
- Anything that adds power (outside tools, rule files, packs, agent proposals) starts **off** and is reviewed by the user.
- The agent has no tool that changes its own permissions, budgets or audit log; a test enforces this.
- Secrets are read only by adapter modules; an architecture test keeps the allowed list.
- A missing provider returns "capability unavailable"; results are never faked.

## Source layout
| Path | Contents |
|---|---|
| `src/` | Interface: `views/`, `studio/`, `i18n/`, window pages |
| `src-tauri/src/lib.rs` | Application setup and core commands |
| `src-tauri/src/rec.rs`, `dxgi.rs`, `fx.rs` | Capture, audio and live effects |
| `src-tauri/src/media.rs`, `studio.rs` | Library, editing and rendering |
| `src-tauri/src/ai/` | Models, agent, tools, permissions, workflows, MCP, rules, skills |
| `src-tauri/src/ai_*.rs` | Commands that connect the AI layer to the interface |
| `src-tauri/packs/`, `skills/` | Built-in packs and skills |
| `scripts/` | Build, release and test scripts |

More detail and the reasons behind decisions: [target architecture](../anyrec/ARCHITECTURE.md) (partly a plan) and the [decision records](../anyrec/adr/).
