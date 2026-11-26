#!/bin/bash
# usage: bench_all.sh "cap fps" ...   (records 11 s of the Edge colour-cycle window and reports quality numbers)
cd /c/Users/sysco/Downloads/AnyRec
F=/c/Users/sysco/AppData/Local/AnyRec/bin/ffmpeg.exe
run() { cap=$1; fps=$2
  echo "await window.__TAURI__.core.invoke('open_dock'); await new Promise(r=>setTimeout(r,2500)); return 1" > scripts/t_dbg.js; node scripts/cdp.mjs AnyRec scripts/t_dbg.js >/dev/null
  sed "s|fps: window.__fps ?? 30 });|fps: $fps, capture: \"$cap\" });|; s|sleep(14000)|sleep(11000)|" scripts/bench/t_bench.js > scripts/bench/t_bench2.js
  timeout 60 node scripts/cdp.mjs "AnyRec Recorder" scripts/bench/t_bench2.js >/dev/null
  echo 'await window.__TAURI__.core.invoke("stop_recording"); await new Promise(r=>setTimeout(r,4000)); const l = await window.__TAURI__.core.invoke("list_media"); return l.filter(m=>m.kind==="video")[0].id' > scripts/t_dbg.js
  node scripts/cdp.mjs AnyRec scripts/t_dbg.js | tr -d '"'; }
for cfg in "$@"; do set -- $cfg
  V=$(run $1 $2); cd /c/Users/sysco/Videos/AnyRec
  n=$($F -v error -ss 2 -t 6 -i "$V" -vf scale=16:9 -f framemd5 - 2>/dev/null | grep -v '^#' | awk -F, '{print $6}' | uniq | wc -l)
  nf=$($F -v error -ss 2 -t 6 -i "$V" -vf scale=16:9 -f framemd5 - 2>/dev/null | grep -vc '^#')
  dur=$($F -hide_banner -i "$V" 2>&1 | grep -o "Duration: [0-9:.]*")
  b=$(node -e "const j=JSON.parse(require('fs').readFileSync('${V%.mp4}.perf.json','utf8'));const s=j.summary;console.log(j.backend+' | enc '+j.encoder+' | capture '+s.avgFps.toFixed(0)+' fps | grab '+s.avgGrabMs.toFixed(1)+' ms | repeats '+s.repeats+' | stall '+Math.round(s.stallMs)+' ms | appCpu '+s.avgAppCpu.toFixed(0)+'%')")
  echo "[$1 @ $2fps] distinct $n of $nf (6 s) $dur | $b"; cd /c/Users/sysco/Downloads/AnyRec
done
