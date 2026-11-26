# Third-party notices

## FFmpeg (bundled with releases)
Releases include an unmodified `ffmpeg.exe`, version 9.1 "essentials" build by Gyan Doshi, licensed under the **GNU General Public License version 3** (it is built with GPL components such as x264 and x265). AnyRec runs it as a separate program.

- Licence text: `FFMPEG-LICENSE.txt` next to the program in the portable zip, and <https://www.gnu.org/licenses/gpl-3.0.html>
- Binary and build details: <https://github.com/GyanD/codexffmpeg/releases/tag/9.1>
- Source code: <https://ffmpeg.org/releases/> and the library sources listed at <https://www.gyan.dev/ffmpeg/builds/>

## Not bundled
- whisper.cpp (MIT), added by the user for captions
- Microsoft Edge WebView2 runtime, part of Windows or downloaded by the installer

## Libraries compiled into AnyRec
Tauri and its plugins (MIT / Apache-2.0), xcap, cpal, hound, image, base64, trash, dirs, windows, rusqlite with SQLite (public domain), sha2, hex, ureq, serde. Exact versions are in `src-tauri/Cargo.lock` and `package-lock.json`; each keeps its own licence.
