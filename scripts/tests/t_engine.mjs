import { markdown } from "../../src/views/agent-md.js";
import { projectFromFilm } from "../../src/studio/fromfilm.js";
import { effectiveKeys, ANIM_IN, ANIM_OUT, ANIM_LOOP, TRANSITIONS, applyTransition, makeClip, newProject, kv } from "../../src/studio/engine.js";
let bad = 0;
const chk = (n, ok) => { if (!ok) { bad++; console.log("FAIL", n); } };
for (const a of Object.keys(ANIM_IN)) for (const o of Object.keys(ANIM_OUT)) for (const l of Object.keys(ANIM_LOOP)) {
  const c = makeClip("video", { dur: 4, animIn: a, animOut: o, animLoop: l });
  const k = effectiveKeys(c);
  for (const p of ["x", "y", "scale", "rotation"]) {
    const arr = k[p];
    for (let i = 1; i < arr.length; i++) if (arr[i].t < arr[i - 1].t - 1e-9) chk(`order ${a}/${o}/${l}/${p}`, false);
    if (arr.length > 140) chk(`too many keys ${l} ${arr.length}`, false);
    for (const q of arr) if (!Number.isFinite(q.v) || !Number.isFinite(q.t)) chk(`nan ${a}/${o}/${l}`, false);
    if (arr.length && (arr[0].t > 0.001 || arr[arr.length - 1].t < 3.999)) chk(`ends ${a}/${o}/${l}/${p}`, false);
  }
}
const p = newProject(); const t = "v1";
const A = makeClip("video", { track: t, start: 0, dur: 3 }), B = makeClip("video", { track: t, start: 3, dur: 3 }), C = makeClip("video", { track: t, start: 7, dur: 2 });
p.clips.push(A, B, C);
for (const k of Object.keys(TRANSITIONS)) { chk("trans " + k, applyTransition(p, B, k)); }
chk("no neighbour", !applyTransition(p, C, "dip"));
chk("loop ken scale", kv(effectiveKeys(makeClip("video", { dur: 4, animLoop: "ken-in" })).scale, 4, 1) > 1.17);
const film = projectFromFilm({ input: { width: 1280, height: 720, fps: 30 }, plan: { title: "F", shots: [{ narration: "one", seconds: 4 }, { narration: "", seconds: 4 }] }, shot_seconds: [4, 4], starts: [0.3, 4], stills: [{ path: "a.png" }, { path: "b.mp4" }], clips: [null, { path: "b.mp4", seconds: 4 }], narration: [{ path: "v.wav", seconds: 3 }, null], music: { path: "m.wav", seconds: 3 } });
const of = (tr) => film.clips.filter((c) => c.track === tr);
chk("film shots", of("v1").length === 2 && of("v1")[0].kind === "image" && of("v1")[1].kind === "video" && of("v1")[1].start === 4);
chk("film voice and captions", of("a1").length === 1 && of("cc").length === 1);
chk("film music covers the film", of("a2").length === 3 && Math.abs(of("a2").reduce((s, c) => s + c.dur, 0) - 8) < 1e-6);
chk("film clips sit on existing tracks", film.clips.every((c) => film.tracks.some((t) => t.id === c.track)));
const md = markdown('<img src=x onerror=1> **b** `c`\n- one\n- two\n```\n<script>');
chk("markdown escapes html", !md.includes("<img") && !md.includes("<script>") && md.includes("<b>b</b>") && md.includes("<code>c</code>") && md.includes("<li dir=\"auto\">two</li>"));
console.log(bad ? "FAILED " + bad : "engine tests passed", Object.keys(ANIM_IN).length * Object.keys(ANIM_OUT).length * Object.keys(ANIM_LOOP).length, "combos");
