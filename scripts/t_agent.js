// Live check of the AI Studio view in the real app. Sends nothing to any service: without a key, sending must be impossible.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const info = await inv("agent_info");
ok("models offered", info.models.filter((m) => m.provider === "anthropic").length >= 1);
location.hash = "#/record"; await sleep(300); sessionStorage.removeItem("agentChat"); location.hash = "#/agent"; for (let i = 0; i < 40 && !q("#agModel option"); i++) await sleep(200); await sleep(800);
ok("AI Studio is in the menu", !!q('[data-go="agent"]'));
ok("empty state with suggestions", qa("[data-idea]").length === 3);
q("[data-idea]").click(); await sleep(200);
ok("a suggestion fills the prompt box", q("#agInput").value.length > 10);
ok("icons render on buttons", !!q("#agSend svg path, #agSend svg rect, #agSend svg circle") && !!q("#agAttach svg path"));
ok("composer controls present", ["#agAttach", "#agMode", "#agModel", "#agEffort", "#agSend"].every((s) => q(s)));
if (!info.connected) {
  ok("without a key, send is disabled and explained", q("#agSend").disabled && /Connect a model/.test(q("#agBanner").innerText));
  let e = null; try { await inv("agent_send", { id: null, text: "hello", files: [], model: info.models[0].ref, effort: "medium" }); } catch (x) { e = String(x); }
  ok("the backend refuses too", !!e && /API key/.test(e), e);
  ok("no chat was created", (await inv("agent_sessions")).length === q("#agList").children.length);
}
let e2 = null; try { await inv("agent_send", { id: null, text: "x", files: [], model: "other", effort: "medium" }); } catch (x) { e2 = String(x); }
ok("unknown model refused", /unknown model/.test(e2 || ""));
let r = await inv("ai_call", { name: "studio.capabilities", args: {}, approvalId: null });
ok("capabilities tool answers", JSON.stringify(r).includes("canRunFully"));
const before = (await inv("ai_status")).policy.mode;
q("#agMode").value = "approval"; q("#agMode").dispatchEvent(new Event("change")); await sleep(500);
ok("the mode picker changes the policy", (await inv("ai_status")).policy.mode === "approval");
q("#agMode").value = before; q("#agMode").dispatchEvent(new Event("change")); await sleep(500);
ok("mode restored", (await inv("ai_status")).policy.mode === before);
ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
return log;
