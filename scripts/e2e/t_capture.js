// End-to-end capture, editing and export in the running app. Run it only against the throwaway copy (run_all.py): it
// records the screen into that copy's recordings folder and deletes every file it makes. Microphone, system sound and
// camera stay off. Window mode needs the colour-cycle page open (scripts/bench/anim.html); without it that part is skipped.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const made = [];
const base = { mode: "screen", monitor: 0, mic: false, system: false, cam: false, cursor: false, ripple: false, quality: "balanced", fps: 30, scaleH: 720, encoder: "cpu", capture: "auto", nameTemplate: "AnyRec e2e {mode}" };
const probe = (id) => inv("probe_media", { id });
const record = async (label, opts, pause = false) => {
  try {
    await inv("start_recording", { opts: { ...base, ...opts } });
    await sleep(2500);
    if (pause) {
      await inv("set_paused", { paused: true });
      const a = (await inv("rec_status")).ms; await sleep(1500); const b = (await inv("rec_status")).ms;
      ok(`${label}: pause stops the clock`, b - a < 200, `${a} -> ${b}`);
      await inv("set_paused", { paused: false }); await sleep(1200);
    } else await sleep(1000);
    const id = await inv("stop_recording"); made.push(id);
    const p = await probe(id);
    ok(`${label}: a playable video is saved`, p.duration > 2 && p.width > 0, `${p.width}x${p.height}, ${p.duration.toFixed(1)} s`);
    return id;
  } catch (e) { ok(`${label}: records`, false, String(e)); try { await inv("discard_recording"); } catch { /* not recording */ } return null; }
};
try {
  ok("a monitor is listed", (await inv("list_monitors")).length > 0);
  const full = await record("full screen", {}, true);
  await record("region", { mode: "region", region: { x: 100, y: 100, w: 640, h: 360 } });
  const win = (await inv("list_windows")).find((w) => /AnyRec load test/.test(w.title));
  if (win) await record("window", { mode: "window", windowId: win.id }); else log.push("SKIP window mode: the test page is not open");
  await record("60 fps", { fps: 60, mode: "region", region: { x: 0, y: 0, w: 640, h: 360 } });
  const encoders = await inv("detect_encoders");
  for (const e of encoders.filter((x) => x !== "cpu")) await record(`hardware encoder ${e}`, { encoder: e, mode: "region", region: { x: 0, y: 0, w: 640, h: 360 } });
  // restart or discard leaves nothing behind
  const before = (await inv("list_media")).length;
  await inv("start_recording", { opts: base }); await sleep(1500); await inv("discard_recording"); await sleep(500);
  ok("a discarded take leaves no file", (await inv("list_media")).length === before);
  const shot = await inv("take_screenshot", { opts: { ...base, mode: "region", region: { x: 0, y: 0, w: 640, h: 360 } } }); made.push(shot);
  ok("a screenshot is saved", /\.png$/.test(shot), shot);
  if (full) {
    const d = (await probe(full)).duration;
    for (const format of ["mp4", "gif", "mp3"]) {
      try {
        const id = await inv("export_video", { id: full, opts: { clips: [{ start: 0, end: Math.min(1.5, d) }], speed: 1, volume: 1, mute: false, format, name: `AnyRec e2e export ${format}` } }); made.push(id);
        ok(`export ${format}`, id.endsWith("." + format), id);
      } catch (e) {
        // a recording without sound has nothing to put in an MP3
        ok(`export ${format}`, format === "mp3" && /audio|sound/i.test(String(e)), String(e));
      }
    }
    try {
      const id = await inv("export_video", { id: "Sample clip.mp4", opts: { clips: [{ start: 0, end: 1 }, { start: 2, end: 3 }], speed: 2, volume: 0.5, mute: false, format: "mp4", name: "AnyRec e2e cut" } }); made.push(id);
      const p = await probe(id); ok("two clips at double speed make a one second video", Math.abs(p.duration - 1) < 0.35, p.duration.toFixed(2));
      const a = await inv("export_video", { id: "Sample clip.mp4", opts: { clips: [{ start: 0, end: 2 }], speed: 1, volume: 1, mute: false, format: "mp3", name: "AnyRec e2e sound" } }); made.push(a);
      ok("export mp3 from a clip with sound", a.endsWith(".mp3"), a);
    } catch (e) { ok("cut, speed and sound export", false, String(e)); }
  }
  let bad = null; try { await inv("probe_media", { id: "..\\x.mp4" }); } catch (e) { bad = String(e); }
  ok("a path outside the library is refused", !!bad, bad);
} finally {
  if (made.length) await inv("delete_media", { ids: made }).catch((e) => log.push("FAIL cleanup :: " + e));
}
ok("every file the test made is removed", !(await inv("list_media")).some((m) => made.includes(m.id)));
return log;
