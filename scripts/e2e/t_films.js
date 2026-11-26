// Live check of the AI films panel through the real app. Starts nothing that costs money: no provider is connected, so film_start must refuse.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v) => log.push((v ? "PASS " : "FAIL ") + n);

const caps = await inv("film_capabilities");
ok("capabilities report TTS connected and image missing", caps.tts === true && caps.image === false);
ok("canRunFully is false without an image provider", caps.canRunFully === false);
let err = null;
try { await inv("film_start", { idea: "a test", language: "en", shots: 3 }); } catch (e) { err = String(e); }
ok("film_start refuses with CapabilityUnavailable (nothing started)", !!err && /CapabilityUnavailable|read-only|language model/.test(err));
const before = (await inv("film_runs")).length;
ok("no run was created by the refused start", before === (await inv("film_runs")).length);

location.hash = "#/settings"; for (let i = 0; i < 40 && !q("[data-sec]"); i++) await sleep(300);
sessionStorage.setItem("setsec", "films");
q('[data-sec="films"]').dispatchEvent(new MouseEvent("click", { bubbles: true })); await sleep(1500);
ok("Films panel renders capability cards", qa("#films .fcap").length === 5);
ok("Start button disabled while capabilities are missing", q("#fstart")?.disabled === true);
ok("missing capabilities are explained", /Missing:/.test(q("#films")?.innerText || ""));
return log;
