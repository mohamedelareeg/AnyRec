// Tiny CDP evaluator: node scripts/cdp.mjs <titleSubstring> <file.js>   (file body is an async function body; its return value is printed)
import fs from "node:fs";
const [title, file] = process.argv.slice(2);
const list = await (await fetch(`http://127.0.0.1:${process.env.CDP_PORT ?? 9222}/json`)).json();
const page = list.find((p) => p.type === "page" && p.title === title);
if (!page) { console.log("no page", title, list.map((p) => p.title)); process.exit(1); }
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
const expr = `(async()=>{${fs.readFileSync(file, "utf8")}})()`;
ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: expr, awaitPromise: true, returnByValue: true, timeout: 280000 } }));
ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id === 1) { console.log(JSON.stringify(d.result?.exceptionDetails ? { err: d.result.exceptionDetails.exception?.description ?? d.result.exceptionDetails.text } : d.result?.result?.value, null, 1)); process.exit(0); } };
