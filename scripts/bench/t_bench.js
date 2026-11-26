const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const S = window.__anyrec.settings;
Object.assign(S, { countdown: 0, mic: false, system: false, cam: false, mode: "screen", fps: window.__fps ?? 30 });
const rec = [...document.querySelectorAll("button")].find((b) => /^Record$/.test(b.textContent.trim()));
rec.click(); await sleep(14000);
return "recording-for-14s";
