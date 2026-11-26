# Install, update and uninstall

[Documentation](../README.md) · Next: [Record](02-recording.md)

## Requirements
- Windows 10 or 11, 64-bit
- Microsoft Edge WebView2 runtime (part of Windows 11; the installer downloads it if missing)
- Free disk space for recordings

## Installer
1. Download `AnyRec-<version>-x64-setup.exe` from the [releases page](https://github.com/mohamedelareeg/AnyRec/releases/latest).
2. Run it. If SmartScreen appears, check that the file came from this repository, then choose **More info → Run anyway**.
3. Choose the language (English or Arabic) and whether to install for yourself or for all users.
4. Start AnyRec from the Start menu.

## Portable
1. Download `AnyRec-<version>-x64-portable.zip`.
2. Unzip it into any folder.
3. Run `AnyRec.exe`. Keep `ffmpeg.exe` next to it.

"Portable" means no installation. Settings are still stored in `%LOCALAPPDATA%\AnyRec` and recordings in `Videos\AnyRec`, shared with an installed copy.

## Verify a download
```powershell
Get-FileHash .\AnyRec-0.1.0-x64-setup.exe -Algorithm SHA256
```
Compare the result with the line in `SHA256SUMS.txt`.

## First start
A setup wizard asks for your profile, devices and recording style, and offers a short tour. Both can be run again from **Settings → Setup check**.

![Setup check](../images/settings-check.png)

## Optional: offline captions
Captions use [whisper.cpp](https://github.com/ggml-org/whisper.cpp), which is not bundled. Put `whisper-cli.exe` (with the DLL files it ships with) and the `ggml-base.en.bin` model into `%LOCALAPPDATA%\AnyRec\whisper`. Only English is supported.

## Update
Run the newer installer over the old one, or replace the portable folder. Settings and recordings are kept.

## Uninstall
Use **Settings → About → Uninstall**, or Windows *Installed apps*. Recordings are never removed. Tick *delete application data* to also remove settings and caches. API keys remain in the Windows Credential Manager until you remove them in AnyRec or in Windows.
