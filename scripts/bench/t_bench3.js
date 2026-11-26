const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const S = window.__anyrec.settings;
const mode = window.__MODE;
Object.assign(S, { countdown: 0, mic: false, system: false, cam: false, mode: "screen", fps: 30, capture: "auto", cursor: false });
if (mode === "fx") { S.cursor = true; S.ripple = true; await inv("set_fx", { cfg: { focus: "dim", zoom: "always", zoomLevel: 1.8, radius: 230, dim: 62 } }); }
if (mode === "window") { const ws = await inv("list_windows"); const w = ws.find((x) => /load test/i.test(x.title ?? x.name ?? "")); S.mode = "window"; S.windowId = w?.id; }
[...document.querySelectorAll("button")].find((b) => /^Record$/.test(b.textContent.trim())).click();
await sleep(8000);
return { mode, window: S.windowId ?? null };
