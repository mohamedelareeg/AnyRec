// Live check of project rule files and the rules editor. __FILES__ is {"dir": a throwaway folder that holds
// .cursor/rules/style.mdc and src/a.ts}, created by the caller. Does nothing if a workspace is already open.
// Removes the rule it creates and restores the autonomy mode.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(300); } return null; };
if ((await inv("workspace_view")).root) return ["SKIP a workspace folder is already open"];
const before = (await inv("ai_status")).policy;
const call = (name, args) => inv("ai_call", { name, args, approvalId: null });
const TEXT = "AnyRec test rule for the editor";
const files = async () => (await inv("rulefiles_list")).files;
const open = async () => { location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="rules"]')); q('[data-sec="rules"]').click(); await until(() => q("#radd") && q("#rfopen")); };
try {
  await inv("ai_set_policy", { policy: { ...before, mode: "assistant" } });
  await inv("workspace_open", { path: F.dir });
  await open(); await until(() => q('[data-rf=".cursor/rules/style.mdc"]'));
  const row = () => q('[data-rf=".cursor/rules/style.mdc"]');
  ok("a Cursor rule file is listed, switched off", !!row() && /off/.test(row().querySelector(".capst").textContent) && /Matching files/.test(row().innerText));
  let r = await call("files.read", { path: "src/a.ts" });
  ok("an off rule is not applied", r.status === "ok" && !r.result.projectRules);
  row().querySelector("[data-rfon]").click(); await until(() => !row().querySelector(".skbody").hidden);
  ok("the file is shown before enabling", /Use strict types/.test(row().querySelector(".skbody").textContent) && !(await files()).find((f) => f.name === "style").enabled);
  row().querySelector("[data-rfon]").click(); await until(async () => (await files()).find((f) => f.name === "style").enabled);
  r = await call("files.read", { path: "src/a.ts" });
  ok("an enabled rule arrives with a matching file", r.result.projectRules?.[0]?.text === "Use strict types.");
  ok("the agent can load it by name", (await call("rule.load", { name: "style" })).result?.text === "Use strict types.");
  await sleep(1200);
  q("#rfnew").click(); await until(() => q("#rfname"));
  q("#rfname").value = "anyrec-test"; q("#rfdesc").value = "A test"; q("#rfalways").checked = true; q("#rfbody").value = "Keep answers short."; q("#rfsave").click();
  await until(async () => (await files()).some((f) => f.name === "anyrec-test"));
  const made = (await files()).find((f) => f.name === "anyrec-test");
  ok("the editor creates a rule file, switched on", made?.enabled && made.kind === "always" && made.body === "Keep answers short.");
  await until(() => q('[data-rf=".anyrec/rules/anyrec-test.mdc"] [data-rfedit]')); await sleep(500);
  q('[data-rf=".anyrec/rules/anyrec-test.mdc"] [data-rfedit]').click(); await until(() => q("#rfbody"));
  q("#rfbody").value = "Keep answers very short."; q("#rfsave").click();
  await until(async () => (await files()).find((f) => f.name === "anyrec-test").body.includes("very"));
  ok("editing keeps it on", (await files()).find((f) => f.name === "anyrec-test").enabled);
  let e = null; try { await inv("rulefile_save", { path: "src/a.ts", text: "x" }); } catch (x) { e = String(x); }
  ok("the editor cannot write other files", !!e, e);
  await sleep(1000);
  q("#rtext").value = TEXT; q("#radd").click(); await until(async () => (await inv("rules_list")).rules.some((x) => x.text === TEXT));
  const id = (await inv("rules_list")).rules.find((x) => x.text === TEXT).id;
  await until(() => q(`[data-rule="${id}"] [data-redit]`)); await sleep(800);
  q(`[data-rule="${id}"] [data-redit]`).click();
  ok("an own rule opens in the form", q("#rtext").value === TEXT && !q("#rcancel").hidden);
  q("#rtext").value = TEXT + " (edited)"; q("#radd").click(); await until(async () => (await inv("rules_list")).rules.some((x) => x.id === id && x.text.endsWith("(edited)")));
  ok("saving changes the same rule", (await inv("rules_list")).rules.find((x) => x.id === id)?.text === TEXT + " (edited)");
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  for (const x of (await inv("rules_list")).rules.filter((x) => x.text.startsWith(TEXT))) await inv("rule_remove", { id: x.id });
  try { await inv("rulefile_delete", { path: ".anyrec/rules/anyrec-test.mdc" }); } catch { /* not created */ }
  await inv("workspace_open", { path: "" });
  await inv("ai_set_policy", { policy: before });
}
ok("test rules removed and folder closed", !(await inv("rules_list")).rules.some((x) => x.text.startsWith(TEXT)) && !(await inv("workspace_view")).root);
return log;
