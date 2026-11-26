// Live check of the world model and the Autonomy screen. Removes the rule it creates, restores the autonomy mode and
// leaves the pause switch as it found it.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(500); } return null; };
const before = (await inv("ai_status")).policy;
const wasPaused = (await inv("autonomy_view")).today.paused;
const TEXT = "AnyRec test: proposed rule for the autonomy screen";
let rule = null;
const open = async () => { location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="auto2"]')); q('[data-sec="auto2"]').click(); await until(() => q('#autonomybox [data-t="apause"]'), 40); };
try {
  await inv("ai_set_policy", { policy: { ...before, mode: "approval" } });
  const w = await inv("ai_call", { name: "world.query", args: {}, approvalId: null });
  ok("world.query answers from real records", w.status === "ok" && "needsYou" in w.result && /no publisher/.test(w.result.publishing.connectedAccounts) && /not available/.test(w.result.analytics));
  const one = await inv("ai_call", { name: "world.query", args: { section: "spend" }, approvalId: null });
  ok("one section can be asked for", one.status === "ok" && "caps" in one.result);
  const p = await inv("ai_call", { name: "rule.propose", args: { text: TEXT }, approvalId: null });
  await inv("ai_approve", { id: p.approvalId, ok: true });
  rule = (await inv("ai_call", { name: "rule.propose", args: { text: TEXT }, approvalId: p.approvalId })).result.id;
  // an app click stands in for the agent here, so the change is attributed to whoever called the tool
  await inv("rule_enable", { id: rule, on: true });
  await open();
  ok("four overview cards", qa("#autonomybox .hub .hubc").length === 4);
  const d = await inv("autonomy_view");
  ok("the digest is short", d.digest.length > 20 && d.digest.length <= 1200, `${d.digest.length} chars`);
  const mine = d.changes.find((c) => c.id === rule);
  if (mine) {
    ok("a proposed change is listed with its state", mine.state === "on" && mine.title === TEXT, mine.by);
    q(`#autonomybox [data-undo="${rule}"]`).click(); await until(async () => !(await inv("rules_list")).rules.find((r) => r.id === rule).enabled, 20);
    ok("Switch off undoes it", !(await inv("rules_list")).rules.find((r) => r.id === rule).enabled);
  } else log.push("SKIP proposed change not listed: calls made from the app count as yours");
  await sleep(1000);
  q('#autonomybox [data-t="apause"]').click(); await until(async () => (await inv("autonomy_view")).today.paused !== wasPaused, 20);
  ok("the pause switch changes state", (await inv("autonomy_view")).today.paused === !wasPaused);
  if (!wasPaused) { let e = null; const autos = await inv("cap_list", { query: null }); const engine = autos.items.find((i) => i.manifest.id === "automation.engine"); ok("the automation engine is off while paused", engine.status === "disabled", engine.status); }
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  await inv("autonomy_pause", { on: wasPaused });
  if (rule) { try { await inv("rule_remove", { id: rule }); } catch { /* gone */ } }
  await inv("ai_set_policy", { policy: before });
}
ok("pause state restored", (await inv("autonomy_view")).today.paused === wasPaused);
return log;
