// Live check of AI Studio's file tree, editor, mentions, retry and edit, against the STAND-IN model server on this PC
// (127.0.0.1:47822, no real model). __FILES__ is {"dir": a throwaway folder holding notes.txt and src/a.ts}. Does nothing
// if a workspace or the test provider already exists; removes the provider and chat it creates.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(300); } return null; };
const ID = "anyrec-test";
if ((await inv("workspace_view")).root || (await inv("llm_providers")).providers.some((p) => p.id === ID)) return ["SKIP a workspace or the test provider already exists"];
let chat = null;
const saved = localStorage.length; void saved;
const type = (el, text) => { el.value = text; el.setSelectionRange(text.length, text.length); el.dispatchEvent(new Event("input")); };
const key = (el, k, o = {}) => el.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...o }));
const session = async () => (await inv("agent_get", { id: chat })).session;
const idle = () => until(async () => { const g = await inv("agent_get", { id: chat }); return !g.running && g.session?.timeline?.some((x) => x.kind === "assistant"); }, 60);
try {
  await inv("llm_save_provider", { id: ID, name: "Stand-in", baseUrl: "http://127.0.0.1:47822/v1", tools: true });
  await inv("llm_set_models", { id: ID, models: ["stand-in-1"] });
  await inv("workspace_open", { path: F.dir });
  sessionStorage.removeItem("agentChat"); location.hash = "#/record"; await sleep(300); location.hash = "#/agent"; await until(() => q('[data-tab="files"]') && q("#agModel option"));
  await sleep(1200);
  q('[data-tab="files"]').click(); await until(() => q('[data-file="notes.txt"]'));
  ok("the file tree lists the folder", !!q('[data-file="notes.txt"]') && !!q('[data-dir="src"]') && !q('[data-file="src/a.ts"]'));
  q('[data-dir="src"]').click(); await until(() => q('[data-file="src/a.ts"]'));
  ok("folders open", !!q('[data-file="src/a.ts"]'));
  q('[data-file="notes.txt"]').click(); await until(() => q("#ageText"));
  ok("a file opens in the editor", q("#ageText").value === "first line\n" && q("#agScroll").hidden);
  type(q("#ageText"), "edited by the check\n");
  ok("unsaved changes are marked", q("#ageState").textContent === "unsaved" && !!q('[data-file="notes.txt"] i'));
  key(q("#ageText"), "s", { ctrlKey: true }); await until(() => !q("#ageState").textContent);
  ok("Ctrl+S saves", (await inv("workspace_read_file", { path: "notes.txt" })).text === "edited by the check\n");
  let e = null; try { await inv("workspace_save_file", { path: "notes.txt", text: "x", seen: "old" }); } catch (x) { e = String(x); }
  ok("a stale save is refused", /changed on disk/.test(e || ""), e);
  q("#ageMention").click(); await sleep(300);
  ok("Mention in chat adds it to the message", q("#agInput").value.includes("@notes.txt") && !q("#agScroll").hidden);
  type(q("#agInput"), "look at @a.t"); await until(() => q(".ag-at button"));
  ok("typing @ suggests files", /src\/a\.ts/.test(q(".ag-at").innerText));
  key(q("#agInput"), "Enter"); await sleep(300);
  ok("Enter picks the suggestion without sending", q("#agInput").value === "look at @src/a.ts " && !(await inv("agent_sessions")).some((s) => /look at/.test(s.title)));
  q("#agModel").value = `${ID}/stand-in-1`; q("#agModel").dispatchEvent(new Event("change"));
  type(q("#agInput"), "check @notes.txt please"); key(q("#agInput"), "Escape"); q("#agSend").click();
  chat = await until(() => sessionStorage.getItem("agentChat"), 30); await idle();
  let s = await session();
  ok("a mentioned file travels with the message", /edited by the check/.test(s.messages[0].content) && s.timeline.find((x) => x.kind === "user").text === "check @notes.txt please");
  const count = s.messages.length;
  await until(() => q('[data-again="retry"]'));
  ok("replies can be copied, retried and edited", !!q(".ag-copy") && !!q('[data-again="edit"]'));
  q('[data-again="retry"]').click(); await sleep(1000); await idle(); await sleep(800);
  s = await session();
  ok("retry replaces the last exchange instead of adding one", s.timeline.filter((x) => x.kind === "user").length === 1 && s.messages.length <= count, `${count} -> ${s.messages.length}`);
  await until(() => q('[data-again="edit"]')); q('[data-again="edit"]').click(); await until(() => q("#agInput").value);
  ok("edit takes the message back into the box", q("#agInput").value === "check @notes.txt please" && (await session()).messages.length === 0);
  type(q("#agInput"), "");
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  if (chat) { try { await inv("agent_delete", { id: chat }); } catch { /* gone */ } sessionStorage.removeItem("agentChat"); }
  try { await inv("llm_remove_provider", { id: ID }); } catch { /* not added */ }
  await inv("workspace_open", { path: "" });
}
ok("test provider removed and folder closed", !(await inv("llm_providers")).providers.some((p) => p.id === ID) && !(await inv("workspace_view")).root);
return log;
