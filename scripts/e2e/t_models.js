// Live check of model providers in the real app against a STAND-IN OpenAI-compatible server on this PC (no real model).
// Needs that server on 127.0.0.1:47822. Removes the provider and chat it creates and restores the default model.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(500); } return null; };
const ID = "anyrec-test", URL_ = "http://127.0.0.1:47822/v1";
if ((await inv("llm_providers")).providers.some((p) => p.id === ID)) return ["SKIP a provider with the test name already exists"];
const wasDefault = (await inv("llm_providers")).default;
let chat = null;
try {
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="models"]')); q('[data-sec="models"]').click(); await until(() => q("#cadd"));
  ok("eleven built-in providers", qa("#modelsbox [data-p]").length >= 11);
  let e = null; try { await inv("llm_save_provider", { id: "openai", name: "x", baseUrl: "https://example.test/v1", tools: true }); } catch (x) { e = String(x); }
  ok("a built-in address cannot be changed", /fixed/.test(e || ""), e);
  e = null; try { await inv("llm_save_provider", { id: ID, name: "x", baseUrl: "http://example.com/v1", tools: true }); } catch (x) { e = String(x); }
  ok("an insecure address is refused", !!e, e);
  q("#cid").value = ID; q("#cname").value = "Stand-in"; q("#curl").value = URL_; q("#cadd").click(); await until(() => q(`[data-p="${ID}"].on`));
  ok("a provider can be added", !!q(`[data-p="${ID}"].on`));
  q("#mfetch").click(); await until(() => q('#mlist option[value="stand-in-1"]'), 30);
  ok("its model list is fetched", !!q('#mlist option[value="stand-in-1"]'));
  q("#mnew").value = "stand-in-1"; q("#madd").click(); await until(() => q('#modelsbox [data-m="stand-in-1"]'), 30);
  ok("a model can be added", !!q('#modelsbox [data-m="stand-in-1"]'));
  const m = (await inv("agent_info")).models.find((x) => x.ref === `${ID}/stand-in-1`);
  ok("a model on this PC is ready without a key or price", m?.ready && m.priced && m.local);
  chat = await inv("agent_send", { id: null, text: "what is going on?", files: [], model: m.ref, effort: "low" });
  const done = await until(async () => { const g = await inv("agent_get", { id: chat }); return !g.running && g.session?.timeline?.length > 1 ? g.session : null; }, 60);
  const kinds = (done?.timeline || []).map((x) => x.kind);
  ok("the agent runs a tool through this provider", done?.timeline.some((x) => x.kind === "tool" && x.name === "world.query" && x.ok), kinds.join(","));
  ok("and answers", done?.timeline.some((x) => x.kind === "assistant" && /stand-in answer/.test(x.text)), done?.timeline.find((x) => x.kind === "error")?.text);
  e = null; try { await inv("agent_send", { id: chat, text: "again", files: [], model: "claude-sonnet-5-5", effort: "low" }); } catch (x) { e = String(x); }
  ok("a chat cannot move to another provider", /another provider/.test(e || ""), e);
  sessionStorage.setItem("agentChat", chat); location.hash = "#/agent"; await until(() => q("#agModel option"));
  ok("the chat screen groups models by provider", qa("#agModel optgroup").length >= 2, qa("#agModel optgroup").map((g) => g.label).join(", "));
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  if (chat) { try { await inv("agent_delete", { id: chat }); } catch { /* gone */ } sessionStorage.removeItem("agentChat"); }
  try { await inv("llm_remove_provider", { id: ID }); } catch { /* not added */ }
}
const after = await inv("llm_providers");
ok("test provider removed", !after.providers.some((p) => p.id === ID) && after.default === wasDefault);
return log;
