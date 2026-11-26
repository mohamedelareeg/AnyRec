// Live check of rules, hooks, the price guard and plugin opt-in in the real app. Removes the rules it adds, creates no post
// and does not switch on any plugin. Before running, replace __FILES__ with {"vid": path of any existing test file}.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const until = async (f, n = 40) => { for (let i = 0; i < n; i++) { if (f()) return true; await sleep(250); } return false; };
const open = async (sec) => { location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q(`[data-sec="${sec}"]`)); q(`[data-sec="${sec}"]`).click(); await sleep(1500); };
const made = [], before = (await inv("social_list")).posts.length;
try {
  await open("rules");
  ok("panel renders with five hooks", qa("#rules [data-hook]").length === 5);
  ok("safety hooks have no switch", !q('[data-hook="hook.cost-guard"] [data-hon]') && !!q('[data-hook="hook.publish-rules"] [data-hon]'));
  let e = null; try { await inv("cap_enable", { id: "hook.cost-guard", on: false }); } catch (x) { e = String(x); }
  ok("the backend refuses to switch off a safety hook", /safety/.test(e || ""), e);
  q("#rtext").value = "AnyRec test: captions carry our tag"; q("#rkind").value = "block"; q("#rkind").dispatchEvent(new Event("change"));
  ok("check fields appear for an enforced rule", q("#rspec").hidden === false);
  q("#rval").value = "#AnyRecTest"; q("#radd").click(); await until(() => /AnyRec test: captions/.test(q("#rules").innerText));
  const rule = (await inv("rules_list")).rules.find((r) => r.text === "AnyRec test: captions carry our tag"); made.push(rule.id);
  ok("a rule added by the user is on", rule.enabled === true);
  let blocked = null; try { await inv("social_schedule", { platform: "youtube", account: "@t", title: "t", caption: "no tag", assetPath: F.vid, privacy: null, scheduled: 4102444800 }); } catch (x) { blocked = String(x); }
  ok("publishing is blocked by the rule", /blocked by rule/.test(blocked || ""), blocked);
  const p = await inv("ai_call", { name: "rule.propose", args: { text: "AnyRec test: proposed by an agent" }, approvalId: null });
  let id = p.result?.id;
  if (p.status === "needs_approval") { await inv("ai_approve", { id: p.approvalId, ok: true }); id = (await inv("ai_call", { name: "rule.propose", args: { text: "AnyRec test: proposed by an agent" }, approvalId: p.approvalId })).result?.id; }
  if (id) { made.push(id); ok("an agent proposal stays off", (await inv("rules_list")).rules.find((r) => r.id === id).enabled === false); }
  else log.push("SKIP agent proposal: " + p.status);
  const plugins = await inv("list_plugins");
  ok("no plugin code reaches the window until switched on", plugins.length > 0 && plugins.every((x) => x.enabled || x.code === null), `${plugins.length} plugin(s)`);
  await open("ai");
  ok("plugins listed with a warning", qa("#plist [data-plug]").length === plugins.length && /full access/.test(q("#plist").innerText));
  await open("aicore");
  ok("a price can be set for each model", qa("#pmodel option").length === 3);
  const info = await inv("agent_info");
  location.hash = "#/agent"; await until(() => q("#agModel option")); await sleep(1000);
  ok("send stays disabled without a key or price", (!info.connected || !info.priced.includes(q("#agModel").value)) && q("#agSend").disabled);
  ok("no post was created", (await inv("social_list")).posts.length === before);
} finally { for (const id of made) { try { await inv("rule_remove", { id }); } catch { /* gone */ } } }
log.push((await inv("rules_list")).rules.some((r) => r.text.startsWith("AnyRec test")) ? "FAIL test rules removed" : "PASS test rules removed");
return log;
