import { effectiveKeys, ANIM_IN, ANIM_OUT, ANIM_LOOP, TRANSITIONS, applyTransition, makeClip, newProject, kv } from "../src/studio/engine.js";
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
console.log(bad ? "FAILED " + bad : "engine tests passed", Object.keys(ANIM_IN).length * Object.keys(ANIM_OUT).length * Object.keys(ANIM_LOOP).length, "combos");
