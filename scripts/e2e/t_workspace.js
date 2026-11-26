// Live check of the workspace in the real app. __DIR__ is a throwaway folder holding hello.txt ("one\ntwo\n") that the caller
// creates and removes. Does nothing if the user already has a workspace open. Restores the autonomy mode.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(500); } return null; };
const DIR = __DIR__;
if ((await inv("workspace_view")).root) return ["SKIP a workspace folder is already open"];
const before = (await inv("ai_status")).policy;
const call = (name, args) => inv("ai_call", { name, args, approvalId: null });
try {
  await inv("ai_set_policy", { policy: { ...before, mode: "assistant" } });
  let r = await call("files.list", {});
  ok("without a folder nothing is reachable", r.status === "error" && /no workspace/.test(r.error), r.error);
  await inv("workspace_open", { path: DIR });
  r = await call("files.read", { path: "hello.txt" });
  ok("a file is read", r.status === "ok" && /1\tone/.test(r.result.text));
  r = await call("files.read", { path: "../outside.txt" });
  ok("outside the folder is refused", r.status === "error", r.error);
  r = await call("files.propose_edit", { path: "hello.txt", old_text: "two", new_text: "TWO", why: "check" });
  ok("an edit is proposed, not made", r.status === "ok" && /1\tone\n2\ttwo/.test((await call("files.read", { path: "hello.txt" })).result.text));
  const edit = r.result.id;
  const cmd = (await call("files.propose_command", { command: "Write-Output anyrec-ran", why: "check" })).result.id;
  location.hash = "#/record"; await sleep(300); location.hash = "#/agent";
  await until(() => qa("#agRight .wschg").length === 2);
  ok("both proposals are shown for review", qa("#agRight .wschg").length === 2 && /\+ TWO/.test(q("#agRight").innerText) && /Write-Output anyrec-ran/.test(q("#agRight").innerText));
  q(`[data-chg="${edit}"] [data-act="apply"]`).click(); await until(() => q(`[data-chg="${edit}"] [data-act="undo"]`), 20);
  ok("Apply changes the file", /2\tTWO/.test((await call("files.read", { path: "hello.txt" })).result.text));
  q(`[data-chg="${edit}"] [data-act="undo"]`).click(); await until(async () => /2\ttwo/.test((await call("files.read", { path: "hello.txt" })).result.text), 20);
  ok("Undo restores it", /2\ttwo/.test((await call("files.read", { path: "hello.txt" })).result.text));
  q(`[data-chg="${cmd}"] [data-act="apply"]`).click();
  const ran = await until(async () => (await call("files.changes", {})).result.find((c) => c.id === cmd && c.state === "applied"), 60);
  ok("Run runs the command and keeps its output", !!ran && /anyrec-ran/.test(ran.output));
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  await inv("workspace_open", { path: "" });
  await inv("ai_set_policy", { policy: before });
}
ok("the folder is closed again", !(await inv("workspace_view")).root);
return log;
