// Live check of the capability registry and Settings > Capabilities. Every switch it flips is restored.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const all = await inv("cap_list", { query: null });
const by = (id) => all.items.find((i) => i.manifest.id === id);
ok("built-in capabilities are registered", all.items.length >= 20, `${all.items.length} items, index ${all.indexTokens} tokens`);
ok("ffmpeg detected on this PC", by("provider.ffmpeg")?.available === true);
ok("missing providers are explained with a fix", by("provider.image")?.available === false && /AI films/.test(by("provider.image").missing[0].fix));
const s = await inv("cap_list", { query: "trim the silence from my video" });
ok("search finds the cutting tool first", s.items[0]?.manifest.id === "tool.footage.cut", s.items.slice(0, 3).map((i) => i.manifest.id).join(", "));
location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; for (let i = 0; i < 60 && !q('[data-sec="caps"]'); i++) await sleep(300);
q('[data-sec="caps"]').click(); for (let i = 0; i < 60 && !q(".capr"); i++) await sleep(300);
ok("the panel lists capabilities", qa(".capr").length === all.items.length);
const row = () => q('[data-cap="tool.app.info"]');
try {
  row().querySelector("[data-on]").click(); await sleep(1500);
  ok("disabling from the panel", row().classList.contains("disabled"));
  const r = await inv("ai_call", { name: "app.info", args: {}, approvalId: null });
  ok("a disabled tool is refused", r.status === "denied" && /disabled/.test(r.reason), r.reason);
  row().querySelector("[data-on]").click(); await sleep(1500);
  ok("enabling again", !row().classList.contains("disabled"));
} finally { await inv("cap_enable", { id: "tool.app.info", on: true }); }
let pe = null; try { await inv("cap_enable", { id: "provider.ffmpeg", on: false }); } catch (e) { pe = String(e); }
ok("providers cannot be switched off here", !!pe && !q('[data-cap="provider.ffmpeg"] [data-on]'));
const policy = (await inv("ai_status")).policy;
try { await inv("ai_set_policy", { policy: { ...policy, mode: "approval" } }); await inv("cap_enable", { id: "automation.film-pipeline", on: false });
  let fe = null; try { await inv("film_start", { idea: "x" }); } catch (e) { fe = String(e); }
  ok("a disabled automation does not start", /film-pipeline is disabled/.test(fe || ""), fe);
} finally { await inv("cap_enable", { id: "automation.film-pipeline", on: true }); await inv("ai_set_policy", { policy }); }
const found = await inv("ai_call", { name: "capability.search", args: { query: "publish to youtube" }, approvalId: null });
ok("agents can search capabilities", found.status === "ok" && JSON.stringify(found.result).includes("social.schedule"));
const input = q("#capq"); input.value = "narration voice"; input.dispatchEvent(new Event("input")); await sleep(1500);
ok("typing filters the panel", qa(".capr").length > 0 && qa(".capr").length < all.items.length);
input.value = ""; input.dispatchEvent(new Event("input"));
return log;
