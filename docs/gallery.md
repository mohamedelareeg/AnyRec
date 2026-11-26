# AnyRec in motion

[Documentation](README.md) · [Full tour video (MP4)](media/anyrec-tour.mp4) · [Test report](development/testing.md)

Every clip was captured from the running app with generated demo files. The AI chat and MCP clips use **local stand-in servers**, not real services. The orange dot is the pointer added by the capture script.

## Start here
### The main areas
![Tour](media/01-tour.gif)

### Recorder dock
![Recorder dock](images/recorder-dock.png)

## Record and edit
### Library
![Library](media/03-library.gif)

### Video editor
![Video editor](media/04-video-editor.gif)

### Screenshot annotation
![Annotate](media/05-annotate-screenshot.gif)

### Studio
![Studio](media/06-studio.gif)

### Recording settings
![Recording settings](media/18-recording-settings.gif)

## AI Studio
### Workspace editor
![Workspace editor](media/07-workspace-editor.gif)

### A chat with a tool call (stand-in server)
![AI chat](media/08-ai-chat-stand-in.gif)

### Model providers
![AI models](media/09-ai-models.gif)

### Permission modes, emergency stop and spend caps
![Permissions](media/10-permissions.gif)

### MCP servers (local test server)
![MCP](media/15-mcp.gif)

## Plan and automate
### Tasks
![Tasks](media/11-tasks.gif)

### Automations
![Automations](media/12-automations.gif)

### Rules
![Rules](media/13-rules.gif)

### Skills
![Skills](media/14-skills.gif)

### Plugin packs
![Plugin packs](media/16-plugin-packs.gif)

### Capabilities
![Capabilities](media/17-capabilities.gif)

## Everywhere
### Command search
![Command search](media/19-command-search.gif)

### Arabic, right-to-left
![Arabic](media/20-arabic.gif)

## Make these again
```powershell
npx tauri build --debug --no-bundle
```
```powershell
python scripts/media/make_gifs.py
```
The scenarios are in [`scripts/media/scenarios.mjs`](../scripts/media/scenarios.mjs).
