# Download the pinned FFmpeg build into src-tauri/bin and check its SHA-256.
#   pwsh scripts/get-ffmpeg.ps1
$ErrorActionPreference = "Stop"
$version = "9.1"
$sha256 = "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd"
$url = "https://github.com/GyanD/codexffmpeg/releases/download/$version/ffmpeg-$version-essentials_build.zip"
$bin = Join-Path $PSScriptRoot ".." "src-tauri" "bin"
$exe = Join-Path $bin "ffmpeg.exe"
$licence = Join-Path $bin "FFMPEG-LICENSE.txt"
if ((Test-Path $exe) -and (Get-Item $exe).Length -gt 1MB -and (Test-Path $licence) -and (Get-Item $licence).Length -gt 5KB) { "FFmpeg already present"; return }
$tmp = Join-Path ([IO.Path]::GetTempPath()) "anyrec-ffmpeg-$version"
New-Item -ItemType Directory -Force $tmp, $bin | Out-Null
$zip = Join-Path $tmp "ffmpeg.zip"
Invoke-WebRequest $url -OutFile $zip
$got = (Get-FileHash $zip -Algorithm SHA256).Hash
if ($got -ne $sha256) { throw "FFmpeg download does not match the pinned checksum (got $got)" }
Expand-Archive $zip $tmp -Force
$root = Join-Path $tmp "ffmpeg-$version-essentials_build"
Copy-Item (Join-Path $root "bin" "ffmpeg.exe") $exe -Force
Copy-Item (Join-Path $root "LICENSE") $licence -Force
"FFmpeg $version ready"
