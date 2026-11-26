// Live check of automations in the real app, including a new-file trigger. The caller creates the test file while this runs
// (it writes "AnyRec auto test.txt" into the recordings folder through the app) and deletes it and the test tasks afterwards.
// Removes the automations it adds and restores the autonomy mode.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const until = async (f, n = 80) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(500); } return null; };
const before = (await inv("ai_status")).policy, made = [];
const autos = async () => (await inv("auto_list")).automations;
try {
  await inv("ai_set_policy", { policy: { ...before, mode: "approval" } });
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="autos"]')); q('[data-sec="autos"]').click(); await until(() => q("#uadd"));
  ok("three ready-made automations offered", qa("#autobox [data-tpl]").length === 3);
  q("#uname").value = "AnyRec test automation"; q("#ukind").value = "manual"; q("#ukind").dispatchEvent(new Event("change"));
  q("#ustep").value = "tool"; q("#ustep").dispatchEvent(new Event("change")); q("#utitle").value = "Read app information"; q("#utool").value = "app.info"; q("#uadd").click();
  const a = await until(async () => (await autos()).find((x) => x.spec.name === "AnyRec test automation")); made.push(a.id);
  ok("a new automation starts off", a.enabled === false);
  await until(() => q(`[data-auto="${a.id}"]`));
  q(`[data-auto="${a.id}"] [data-u="dry"]`).click(); await sleep(1200);
  ok("the dry run explains what would happen", /runs by itself/.test(q(`[data-auto="${a.id}"] .udry`).innerText), q(`[data-auto="${a.id}"] .udry`).innerText.replace(/\n/g, " | "));
  ok("a dry run creates nothing", (await autos()).find((x) => x.id === a.id).runs.length === 0);
  q(`[data-auto="${a.id}"] [data-u="run"]`).click();
  const done = await until(async () => { const x = (await autos()).find((x) => x.id === a.id); return x.runs[0]?.outcome === "done" ? x : null; });
  ok("run now completes through the task runner", !!done);
  // a new file in the recordings folder
  const ev = await inv("auto_add", { spec: { name: "AnyRec test file watcher", trigger: { kind: "event", event: "recording.added" }, conditions: [{ field: "name", op: "contains", value: "AnyRec auto test" }], steps: [{ kind: "todo", title: "Look at {{event.name}}", tool: "", args: null }], max_per_day: 3 } }); made.push(ev);
  await inv("auto_enable", { id: ev, on: true });
  await sleep(14000); // let the watcher remember what already exists
  await inv("write_text", { name: "AnyRec auto test.txt", content: "test" });
  const fired = await until(async () => { const x = (await autos()).find((x) => x.id === ev); return x.runs.length ? x : null; }, 90);
  ok("a new file triggers the automation", !!fired);
  const tasks = await inv("task_list");
  ok("the file name fills the step", tasks.some((t) => /^Look at AnyRec auto test.*\.txt$/.test(t.title)));
  let e = null; try { await inv("auto_run_now", { id: ev }); } catch (x) { e = String(x); }
  ok("an event automation cannot be run by hand", /needs its event/.test(e || ""), e);
  await inv("cap_enable", { id: "automation.engine", on: false });
  let off = null; try { await inv("auto_run_now", { id: a.id }); } catch (x) { off = String(x); } finally { await inv("cap_enable", { id: "automation.engine", on: true }); }
  ok("switching the engine off stops runs", /disabled/.test(off || ""), off);
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  for (const id of made) { try { await inv("auto_remove", { id }); } catch { /* gone */ } }
  for (const t of (await inv("task_list")).filter((t) => !t.parent && t.title.startsWith("Automation: AnyRec test"))) { try { await inv("task_control", { id: t.id, action: "cancel" }); } catch { /* finished */ } }
  await inv("ai_set_policy", { policy: before });
}
ok("the test automations are removed", !(await autos()).some((x) => x.spec.name.startsWith("AnyRec test")));
return log;
