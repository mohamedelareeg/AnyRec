// Runtime audit: visit every screen of the running app, collect errors and blocked resources, and probe the security fixes.
// Read-only for user data: it creates nothing and deletes nothing. Run it against a packaged (non-dev) build so the CSP applies.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const errors = [], blocked = [];
addEventListener("error", (e) => errors.push(String(e.message || e.target?.src || e.target?.tagName)), true);
addEventListener("unhandledrejection", (e) => errors.push("rejection: " + e.reason));
addEventListener("securitypolicyviolation", (e) => blocked.push(`${e.violatedDirective} ${e.blockedURI} @${(e.sourceFile || "").split("/").pop()}`));
const origError = console.error; console.error = (...a) => { errors.push(a.map(String).join(" ")); origError(...a); };
const seen = [];
const check = (name) => { const t = q("#view")?.innerText || ""; seen.push(name); if (!t.trim() || /Something went wrong/.test(t)) ok("screen " + name, false, t.slice(0, 120)); };
ok("packaged build (not the dev server)", !/localhost:5173/.test(location.href), location.href);
const slow = [];
for (const r of ["record", "agent", "library", "studio", "settings"]) { const t0 = Date.now(); location.hash = "#/" + r; await sleep(200); while (!(q("#view")?.innerText || "").trim() && Date.now() - t0 < 20000) await sleep(100); if (Date.now() - t0 > 1500) slow.push(`${r} ${Date.now() - t0} ms`); await sleep(800); check(r); }
log.push("INFO slow first paint: " + (slow.join(", ") || "none"));
location.hash = "#/settings"; for (let i = 0; i < 100 && !q("[data-sec]"); i++) await sleep(200);
const secs = qa("[data-sec]").map((b) => b.dataset.sec);
for (const s of secs) { q(`[data-sec="${s}"]`).click(); await sleep(900); check("settings/" + s); }
const media = await inv("list_media");
for (const kind of ["video", "image"]) { const m = media.find((x) => x.kind === kind); if (!m) { log.push(`SKIP no ${kind} in the library to open`); continue; } location.hash = "#/edit/" + encodeURIComponent(m.id); await sleep(3000); check("editor/" + kind); if (kind === "video") ok("library video loads under the policy", (q("video")?.readyState ?? 0) >= 1, String(q("video")?.readyState)); }
location.hash = "#/record"; await sleep(800);
ok(`${seen.length} screens opened`, seen.length >= 5 + secs.length);
// security probes
const refused = async (cmd, args) => { try { await inv(cmd, args); return false; } catch { return true; } };
ok("a file cannot be launched through open_path", await refused("open_path", { path: "C:\\Windows\\System32\\notepad.exe" }));
ok("a non-web link is refused", await refused("open_url", { url: "file:///C:/Windows" }));
ok("a link with a space or quote is refused", await refused("open_url", { url: 'https://a.example" & calc' }));
ok("the app will not write a script file", await refused("write_text", { name: "x.bat", content: "echo" }));
ok("recovery cannot delete outside the cache", await refused("recover_recording", { path: "C:\\Windows\\..\\nothing.mp4", discard: true }));
ok("no screen raised an error", errors.length === 0, errors.slice(0, 8).join(" | "));
ok("nothing legitimate was blocked", blocked.length === 0, [...new Set(blocked)].slice(0, 8).join(" | "));
window.__pwned = 0; const d = document.createElement("div"); d.innerHTML = '<img src="x" onerror="window.__pwned=1">'; document.body.append(d); await sleep(800); d.remove();
ok("injected inline handlers do not run", window.__pwned === 0);
await inv("open_dock"); await sleep(2500);
return log;
