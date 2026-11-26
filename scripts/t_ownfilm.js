// Live end-to-end check in the real app: own script + own files -> film -> Open in Studio -> Studio export.
// Before running, replace __FILES__ with {"img":…,"vid":…,"voice":…,"music":…} (test inputs made by the caller). Uses no AI service. Restores the autonomy mode.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const before = (await inv("ai_status")).policy;
await inv("ai_set_policy", { policy: { ...before, mode: "approval" } });
try {
  let err = null; try { await inv("film_start", { idea: "", script: { shots: [{ narration: "x" }] }, media: [] }); } catch (e) { err = String(e); }
  ok("a shot without picture or description is refused", !!err && /picture|description/.test(err), err);
  const script = { title: "AnyRec self test", shots: [{ narration: "This film uses my own picture and a Windows voice.", seconds: 5 }, { narration: "", seconds: 0 }, { narration: "My own recording.", seconds: 4 }] };
  const run = await inv("film_start", { idea: "", language: "en", script, media: [{ visual: F.img }, { visual: F.vid }, { visual: F.img, audio: F.voice }], music: F.music });
  let s; for (let i = 0; i < 100; i++) { await sleep(300); s = await inv("film_status", { runId: run }); if (s.approval || s.state === "failed") break; }
  ok("waits for approval with no AI service", !!s.approval, s.error || s.state);
  await inv("film_decide", { runId: run, approvalId: s.approval.id, ok: true });
  for (let i = 0; i < 400; i++) { await sleep(500); s = await inv("film_status", { runId: run }); if (["done", "failed", "cancelled"].includes(s.state)) break; }
  ok("film finished", s.state === "done" && !!s.result?.out, s.error || s.result?.out);
  ok("quality report", !!s.result?.qa, JSON.stringify(s.result?.qa?.issues));

  // through the real UI: Settings > AI films > previous film > Open in Studio
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; for (let i = 0; i < 40 && !q("[data-sec]"); i++) await sleep(300);
  q('[data-sec="films"]').dispatchEvent(new MouseEvent("click", { bubbles: true })); await sleep(1500);
  ok("own-material form renders", !!q("#ostart") && qa(".fshot").length === 1);
  q("#oadd").click(); await sleep(1200);
  ok("a shot can be added", qa(".fshot").length === 2);
  q(`[data-run="${run}"]`).click(); await sleep(1500);
  ok("Open in Studio button", !!q("#fstudio"));
  q("#fstudio").click(); for (let i = 0; i < 40 && !q("#cv"); i++) await sleep(300);
  await sleep(2000);
  ok("Studio editor opened on the film", q("#pname")?.value === "AnyRec self test", q("#pname")?.value);
  const list = await inv("studio_list"); const mine = list.find((p) => p.name === "AnyRec self test");
  const proj = await inv("studio_load", { id: mine.id });
  const count = (t) => proj.clips.filter((c) => c.track === t).length;
  ok("3 shots, voices, captions and music on the timeline", count("v1") === 3 && count("a1") === 3 && count("cc") === 2 && count("a2") >= 1, [count("v1"), count("a1"), count("cc"), count("a2")].join("/"));
  q("#export").click(); await sleep(500); q("#xname").value = "AnyRec self test export"; q("#xgo").click();
  for (let i = 0; i < 300 && !q("#xopen"); i++) await sleep(500);
  ok("Studio exports the film project", !!q("#xopen"), q("#xtxt")?.textContent);
  q("#xclose")?.click();
  ok("film projects export at film loudness by default", proj.normalize === true);
  log.push(JSON.stringify({ project: mine.id, film: s.result.out, seconds: s.result.seconds }));
} finally { await inv("ai_set_policy", { policy: before }); }
return log;
