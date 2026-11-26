// Live check of plugin packs and the capabilities hub in the real app. Installs one example and removes it again.
// Does nothing if that example is already installed, so a user's own copy is never touched.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(500); } return null; };
const NAME = "shorts-factory";
const open = async (sec) => { location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q(`[data-sec="${sec}"]`)); q(`[data-sec="${sec}"]`).click(); await sleep(1200); };
const counts = async () => { const [r, a, u, s] = await Promise.all([inv("rules_list"), inv("agent_profiles"), inv("auto_list"), inv("skill_list")]); return [r.rules.length, a.agents.length, u.automations.length, s.skills.length].join("/"); };
if ((await inv("pack_list")).installed.some((p) => p.name === NAME)) return ["SKIP the example pack is already installed"];
const before = await counts();
try {
  await open("packs"); await until(() => q(`[data-ex="${NAME}"]`));
  ok("four example packs offered", qa("#packsbox [data-ex]").length === 4);
  q(`[data-ex="${NAME}"]`).click(); await until(() => q(".pkr"));
  const text = q(".pkr").innerText;
  ok("the review names what it adds and what it can use", /short-clip-checklist/.test(text) && /footage\.analyze/.test(text) && /not signed/.test(text));
  ok("reviewing installs nothing", (await counts()) === before);
  let e = null; try { await inv("pack_install", { example: NAME, path: null, hash: "different" }); } catch (x) { e = String(x); }
  ok("a different content than reviewed is refused", /review it again/.test(e || ""), e);
  q(".pkr [data-install]").click(); await until(() => q(`[data-pack="${NAME}"]`));
  const autos = (await inv("auto_list")).automations.filter((a) => a.author === "pack:" + NAME);
  const rules = (await inv("rules_list")).rules.filter((r) => r.author === "pack:" + NAME);
  const agent = (await inv("agent_profiles")).agents.find((a) => a.name === "shorts-planner");
  ok("installed switched off", rules.length === 1 && !rules[0].enabled && agent && !agent.enabled && autos.length === 1 && !autos[0].enabled);
  q(`[data-pack="${NAME}"] [data-on]`).click(); await until(async () => (await inv("agent_profiles")).agents.find((a) => a.name === "shorts-planner")?.enabled, 20);
  ok("enabling turns on the agent but not the automation", (await inv("agent_profiles")).agents.find((a) => a.name === "shorts-planner").enabled && !(await inv("auto_list")).automations.find((a) => a.id === autos[0].id).enabled);
  await open("caps"); await until(() => qa("#hub .hubc").length >= 8);
  ok("the hub shows eight overview cards", qa("#hub .hubc").length === 8, qa("#hub .hubo b").map((b) => b.textContent).join(", "));
  q('#hub [data-hub="autos"]').click(); await sleep(1200);
  ok("a card opens its section", !!q("#autobox"));
  await open("caps"); await until(() => q("#hub [data-ask]"));
  q("#hub [data-ask]").click(); await until(() => q("#agInput")?.value, 20);
  ok("Create with AI fills the chat box and sends nothing", q("#agInput").value.length > 5);
  q("#agInput").value = "";
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally { try { await inv("pack_remove", { name: NAME }); } catch { /* not installed */ } }
const after = await counts();
ok("removing the pack leaves nothing behind", after === before, `${before} -> ${after}`);
return log;
