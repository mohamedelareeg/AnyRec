// node scripts/shot.mjs <title> <out.png> [js-file-to-run-first]
import fs from "node:fs";
const [title, out, pre] = process.argv.slice(2);
const list = await (await fetch("http://127.0.0.1:9222/json")).json();
const page = list.find((p) => p.type === "page" && p.title === title);
if (!page) { console.log("no page", list.map((p) => p.title)); process.exit(1); }
const ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r));
let id = 0; const call = (method, params = {}) => new Promise((res) => { const i = ++id; const h = (m) => { const d = JSON.parse(m.data); if (d.id === i) { ws.removeEventListener("message", h); res(d.result); } }; ws.addEventListener("message", h); ws.send(JSON.stringify({ id: i, method, params })); });
if (pre) await call("Runtime.evaluate", { expression: `(async()=>{${fs.readFileSync(pre, "utf8")}})()`, awaitPromise: true, returnByValue: true });
const r = await call("Page.captureScreenshot", { format: "png" });
fs.writeFileSync(out, Buffer.from(r.data, "base64")); console.log("saved"); process.exit(0);
