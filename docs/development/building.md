# Building and testing

[Documentation](../README.md)

## Requirements
Windows 10/11, Node.js 22, Rust stable (MSVC) with the Visual Studio C++ build tools, PowerShell 7.

## Commands
| Purpose | Command |
|---|---|
| Install packages | `npm ci` |
| Fetch the pinned FFmpeg | `pwsh scripts/get-ffmpeg.ps1` |
| Run the app in development | `npx tauri dev` |
| Fast tests | `npm test` |
| All checks (as CI runs them) | `npm run smoke` |
| Build the installer | `npx tauri build --bundles nsis` |
| Collect release files | `pwsh scripts/package.ps1` |

Some tests synthesise speech and render video, so they need Windows and FFmpeg on `PATH` or in `%LOCALAPPDATA%\AnyRec\bin`.

## Checks in the running app
Scripts in `scripts/e2e/` drive a running app through the Chrome DevTools Protocol. Start the app with debugging enabled, in a development session only:

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"; npx tauri dev
```

```powershell
node scripts/cdp.mjs AnyRec scripts/e2e/t_walk.js
```

Read the first lines of a script: some need a mock server or a throwaway folder.

## All in-app checks and the clips
`python scripts/e2e/run_all.py` runs every check on a throwaway copy, and `python scripts/media/make_gifs.py` remakes the clips. Both need a debug build (`npx tauri build --debug --no-bundle`). The capture check records the screen into its temporary folder and deletes the files.

## Isolated demo data
Debug builds honour `ANYREC_DATA_DIR` and `ANYREC_MEDIA_DIR`, so tests and screenshots never touch your own settings or recordings. Release builds ignore them. API keys in the Windows Credential Manager are not isolated.

## Version
`node scripts/version.mjs` prints the version and fails if the five files that carry it disagree.
