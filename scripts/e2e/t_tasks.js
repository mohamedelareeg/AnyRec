// Live check of the task system in the real app. Creates its own tasks (titles start "AnyRec test"), cancels what it leaves open,
// and restores the autonomy mode. Task history is append-only by design, so finished test tasks remain listed.
// Before running, replace __FILES__ with {"img": path of a test picture}.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const call = (name, args, approvalId = null) => inv("ai_call", { name, args, approvalId });
const get = async (id) => (await inv("task_list")).find((t) => t.id === id);
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(500); } return null; };
const before = (await inv("ai_status")).policy;
const made = [];
try {
  await inv("ai_set_policy", { policy: { ...before, mode: "approval" } });
  // the user's own to-do through the screen
  location.hash = "#/record"; await sleep(300); sessionStorage.setItem("taskTab", "all"); sessionStorage.removeItem("taskOpen"); location.hash = "#/tasks";
  await until(() => q("#tkadd"), 20);
  ok("Tasks is in the menu and renders", !!q('[data-go="tasks"]') && !!q("#tklist"));
  q("#tktitle").value = "AnyRec test todo"; q("#tksteps").value = "first step\nsecond step"; q("#tkadd").click(); await sleep(1500);
  const root = (await inv("task_list")).filter((t) => t.title === "AnyRec test todo" && !t.parent).pop(); made.push(root.id);
  const row = () => q(`[data-task="${root.id}"]`);
  row().querySelector("[data-toggle]").click(); await sleep(800);
  qa(`[data-task="${root.id}"] [data-task] [data-toggle]`)[0].click(); await sleep(800);
  row().querySelector("[data-pass]").click(); await sleep(1500);
  ok("ticking a step updates computed progress", (await get(root.id)).progress === 50, String((await get(root.id)).progress));
  // a tool task goes through approval and ends with evidence
  const made2 = await call("task.create", { title: "AnyRec test tool task", kind: "tool", input: { tool: "app.info", args: {} }, checks: [{ text: "the tool answered", kind: "auto", validator: { type: "tool_ok" } }] });
  ok("creating a task asks first", made2.status === "needs_approval");
  await inv("ai_approve", { id: made2.approvalId, ok: true });
  const c = await call("task.create", { title: "AnyRec test tool task", kind: "tool", input: { tool: "app.info", args: {} }, checks: [{ text: "the tool answered", kind: "auto", validator: { type: "tool_ok" } }] }, made2.approvalId);
  made.push(c.result.id);
  const done = await until(async () => { const t = await get(c.result.id); return t && t.status === "done" ? t : null; });
  ok("the runner finishes a read-only tool task with evidence", !!done && !!done.checks[0].evidence, done?.checks[0].evidence?.slice(0, 60));
  // a film appears as a task tree
  const run = await inv("film_start", { idea: "", language: "en", script: { title: "AnyRec test film", shots: [{ narration: "", seconds: 3 }] }, media: [{ visual: F.img }] });
  const film = await until(async () => { const l = await inv("task_list"); const r = l.find((t) => t.reference === "film:" + run); const gate = r && l.find((t) => t.parent === r.id && t.kind === "film.review"); return gate && gate.status === "waiting_approval" ? r : null; });
  ok("a film shows as tasks waiting at its approval", !!film);
  made.push(film.id);
  const st = await inv("film_status", { runId: run });
  await inv("film_decide", { runId: run, approvalId: st.approval.id, ok: true });
  const finished = await until(async () => { const t = await get(film.id); return t && ["done", "failed"].includes(t.status) ? t : null; }, 120);
  const kids = (await inv("task_list")).filter((t) => t.parent === film.id);
  ok("the film tree completes with evidence", finished?.status === "done", `${finished?.status} ${finished?.progress}% ${kids.filter((k) => k.status !== "done").map((k) => k.title + ":" + k.status + " " + (k.checks.find((x) => x.status === "failed")?.note || k.error || "")).join("; ")}`);
  const asm = kids.find((k) => k.kind === "film.assemble");
  ok("the video check records the real file", /\.mp4: \d/.test(asm?.checks[1]?.evidence || ""), asm?.checks[1]?.evidence);
  log.push(JSON.stringify({ film: (await inv("film_status", { runId: run })).result?.out }));
  q('#tktab [data-tab="inbox"]').click(); await sleep(1000);
  ok("the inbox lists what waits for the user", qa("#tklist [data-task]").length >= 1);
  q('#tktab [data-tab="all"]').click(); await sleep(800);
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  for (const id of made) { try { await inv("task_control", { id, action: "cancel" }); } catch { /* already finished */ } }
  await inv("ai_set_policy", { policy: before });
}
return log;
