// Live check of the Publishing panel and the new tools in the real app. Creates no posts: invalid input must be refused.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v) => log.push((v ? "PASS " : "FAIL ") + n);

const st = await inv("ai_status");
ok("26 tools registered (adds footage.*, film.*, social.*)", st.tools === 26);
const names = (await inv("ai_tools")).map((t) => t.name);
ok("film/social/footage tools present", ["film.start", "film.status", "social.list", "social.schedule", "footage.analyze", "footage.cut"].every((n) => names.includes(n)));
let e1 = null; try { await inv("social_schedule", { platform: "youtube", account: "@x", title: "t", caption: "", assetPath: "C:/definitely/missing.mp4", privacy: null, scheduled: 1 }); } catch (e) { e1 = String(e); }
ok("scheduling a missing file is refused", !!e1 && /does not exist/.test(e1));
let e2 = null; try { await inv("social_schedule", { platform: "myspace", account: "@x", title: "t", caption: "", assetPath: "x", privacy: null, scheduled: 1 }); } catch (e) { e2 = String(e); }
ok("unknown platform is refused", !!e2);
const list = await inv("social_list");
ok("no platform is reported as connected", list.connected.length === 0 && list.limits.length === 3);
ok("metrics are never invented", (await inv("social_metrics", { id: "none" })).available === false);

location.hash = "#/settings"; for (let i = 0; i < 40 && !q("[data-sec]"); i++) await sleep(300);
sessionStorage.setItem("setsec", "social");
q('[data-sec="social"]').dispatchEvent(new MouseEvent("click", { bubbles: true })); await sleep(1500);
ok("Publishing panel renders 3 platform cards", qa("#social .fcap").length === 3);
ok("form and calendar present", !!q("#spgo") && /calendar/i.test(q("#social").innerText));

// hosted-provider form on the films panel
sessionStorage.setItem("setsec", "films");
q('[data-sec="films"]').dispatchEvent(new MouseEvent("click", { bubbles: true })); await sleep(1500);
ok("hosted provider forms render for image and voice", qa(".fprov").length === 2);
let e3 = null; try { await inv("ai_set_hosted", { kind: "image", config: { base_url: "http://insecure.example", model: "m", voice: "", languages: [], usd_per_unit: 0, licence: "" } }); } catch (e) { e3 = String(e); }
ok("an insecure provider URL is refused", !!e3 && /https/.test(e3));
return log;
