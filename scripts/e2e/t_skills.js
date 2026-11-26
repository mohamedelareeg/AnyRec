// Live check of skills in the real app. Imports a test skill and removes it again; exports one built-in (the caller deletes it).
// Before running, replace __FILES__ with {"skill": path of a test SKILL.md in a folder named anyrec-test-skill}.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const until = async (f, n = 40) => { for (let i = 0; i < n; i++) { if (f()) return true; await sleep(250); } return false; };
const load = (name) => inv("ai_call", { name: "skill.load", args: { name }, approvalId: null });
try {
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="skills"]')); q('[data-sec="skills"]').click(); await until(() => q("#skills [data-skill]"));
  ok("13 built-in skills listed", qa("#skills [data-skill]").length >= 13, String(qa("#skills [data-skill]").length));
  q('[data-skill="youtube-package"] [data-sk="view"]').click(); await sleep(800);
  ok("a skill can be read before use", /YouTube package/.test(q('[data-skill="youtube-package"] .skbody').textContent));
  const r = await load("youtube-package");
  ok("an agent loads an enabled skill", r.status === "ok" && /70 characters/.test(JSON.stringify(r.result)), r.status);
  const imp = await inv("skill_import", { path: F.skill });
  ok("import leaves scripts behind", imp.files === 2 && JSON.stringify(imp.skipped).includes("scripts"), JSON.stringify(imp.skipped));
  const before = await load("anyrec-test-skill");
  ok("an imported skill is not usable until enabled", before.status === "error" && /quarantined/.test(before.error), before.error);
  await inv("cap_enable", { id: "skill.anyrec-test-skill", on: true });
  ok("after enabling it loads", (await load("anyrec-test-skill")).status === "ok");
  const file = await inv("ai_call", { name: "skill.read", args: { name: "anyrec-test-skill", path: "references/more.md" }, approvalId: null });
  ok("reference files load on request", file.status === "ok" && /extra detail/.test(file.result.text || JSON.stringify(file.result)));
  const found = await inv("cap_list", { query: "make a youtube title and description" });
  ok("search selects the matching skill", found.items[0]?.manifest.id === "skill.youtube-package", found.items.slice(0, 3).map((i) => i.manifest.id).join(", "));
  log.push(JSON.stringify({ exported: await inv("skill_export", { name: "trailer-cutting" }) }));
  let e = null; try { await inv("skill_remove", { name: "youtube-package" }); } catch (x) { e = String(x); }
  ok("built-in skills cannot be removed", /built-in/.test(e || ""), e);
} finally { try { await inv("skill_remove", { name: "anyrec-test-skill" }); } catch { /* not installed */ } }
ok("the test skill is gone", !(await inv("skill_list")).skills.some((s) => s.manifest.id === "skill.anyrec-test-skill"));
ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
return log;
