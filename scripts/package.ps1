# Collect the release files into release/v<version>: installer, portable zip and checksums.
# Run after:  npx tauri build --bundles nsis
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$v = (node scripts/version.mjs)
if ($LASTEXITCODE -ne 0) { throw "version files disagree" }
$out = "release/v$v"
$stage = "$out/portable"
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "src-tauri/target/release/bundle/nsis/AnyRec_${v}_x64-setup.exe" "$out/AnyRec-$v-x64-setup.exe" -Force
Copy-Item "src-tauri/target/release/anyrec.exe" "$stage/AnyRec.exe" -Force
Copy-Item "src-tauri/bin/ffmpeg.exe", "src-tauri/bin/FFMPEG-LICENSE.txt", "COPYRIGHT.txt", "THIRD_PARTY_NOTICES.md" $stage -Force
Copy-Item "docs/PORTABLE.txt" "$stage/README.txt" -Force
if (Test-Path "src-tauri/target/release/anyrec-mcp.exe") { Copy-Item "src-tauri/target/release/anyrec-mcp.exe" $stage -Force }
Compress-Archive "$stage/*" "$out/AnyRec-$v-x64-portable.zip" -Force
Remove-Item $stage -Recurse -Force
Get-ChildItem $out -File | Where-Object Name -ne "SHA256SUMS.txt" |
  ForEach-Object { "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)" } |
  Set-Content "$out/SHA256SUMS.txt"
Get-ChildItem $out | Select-Object Name, Length
