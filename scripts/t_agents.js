// Live check of agent profiles in the real app. Calls no model. Removes the profiles it adds.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const until = async (f, n = 40) => { for (let i = 0; i < n; i++) { if (f()) return true; await sleep(250); } return false; };
const NAME = "anyrec-test-agent";
const mine = async () => (await inv("agent_profiles")).agents.find((a) => a.name === NAME);
try {
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="agents"]')); q('[data-sec="agents"]').click(); await until(() => q("#gadd") && qa("[data-ag]").length >= 4);
  ok("four built-in agents listed", qa("[data-ag]").length >= 4);
  q("#gname").value = NAME; q("#gdesc").value = "Checks the agents screen."; q("#gins").value = "Only list recordings."; q("#gadd").click(); await sleep(1200);
  ok("an agent with no tools is refused", !(await mine()));
  q('.gtools input[value="media.list"]').checked = true; q("#gadd").click(); await until(() => q(`[data-ag="${NAME}"]`));
  const a = await mine();
  ok("an agent I add is on, with its limits", a?.enabled === true && a.tools.join() === "media.list" && a.max_steps === 8, JSON.stringify(a?.tools));
  q(`[data-ag="${NAME}"] [data-on]`).click(); await sleep(1200);
  ok("switching it off", (await mine()).enabled === false);
  location.hash = "#/agent"; await until(() => qa("#agWho option").length > 1); await sleep(800);
  const options = () => qa("#agWho option").map((o) => o.value);
  ok("the chat offers the enabled agents", options().includes("") && options().includes("script-writer") && !options().includes(NAME), options().join(","));
  const p = await inv("ai_call", { name: "agent.list", args: {}, approvalId: null });
  ok("agents can be listed as a tool", p.status === "ok");
  let e = null; try { await inv("agent_profile_remove", { name: "script-writer" }); } catch (x) { e = String(x); }
  ok("built-in agents cannot be removed", /switched off, not removed/.test(e || ""), e);
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally { try { await inv("agent_profile_remove", { name: NAME }); } catch { /* not added */ } }
ok("the test agent is removed", !(await mine()));
return log;
