#!/bin/bash
# usage: bench_mode.sh fx|window|plain
cd /c/Users/sysco/Downloads/AnyRec
m=$1
sed "s|const mode = window.__MODE;|const mode = \"$m\";|; s|return { mode, window: S.windowId ?? null };|return { mode, window: S.windowId ?? null, msg: document.querySelector('.msg')?.textContent ?? null };|" scripts/bench/t_bench3.js > scripts/bench/t_bench4.js
echo "await window.__TAURI__.core.invoke('open_dock'); await new Promise(r=>setTimeout(r,2500)); return 1" > scripts/t_dbg.js; node scripts/cdp.mjs AnyRec scripts/t_dbg.js >/dev/null
timeout 60 node scripts/cdp.mjs "AnyRec Recorder" scripts/bench/t_bench4.js | tr -d '\n'; echo
echo 'try { await window.__TAURI__.core.invoke("stop_recording"); } catch (e) { return "stop: " + e; } await new Promise(r=>setTimeout(r,4000)); await window.__TAURI__.core.invoke("set_fx", { cfg: { focus: "off", zoom: "off", zoomLevel: 1.8, radius: 230, dim: 62 } }); const l = await window.__TAURI__.core.invoke("list_media"); return l.filter(m=>m.kind==="video")[0].id' > scripts/t_dbg.js
V=$(node scripts/cdp.mjs AnyRec scripts/t_dbg.js | tr -d '"'); echo "== $m: $V"
cd "/c/Users/sysco/Videos/AnyRec" || exit 0; F=/c/Users/sysco/AppData/Local/AnyRec/bin/ffmpeg.exe
$F -hide_banner -i "$V" 2>&1 | grep -E "Duration|Stream #0:0" | cut -c1-110
node -e "const j=JSON.parse(require('fs').readFileSync('${V%.mp4}.perf.json','utf8'));const s=j.summary;console.log(j.backend,'| capture',s.avgFps.toFixed(0),'fps | grab',s.avgGrabMs.toFixed(1),'ms | repeats',s.repeats,'| stall',Math.round(s.stallMs),'ms | appCpu',s.avgAppCpu.toFixed(0)+'%')" 2>&1 | tail -1
