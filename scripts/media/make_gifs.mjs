// Drive a running throwaway copy of AnyRec through its scenarios and turn each into a GIF, plus one tour video.
// Started by make_gifs.py, which prepares the demo data and the stand-in servers. Frames come from the app's own web view,
// so nothing else on the screen can appear.   node make_gifs.mjs <config.json> [scenario names...]
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";

const cfg = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const only = process.argv.slice(3);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function connect(title) {
  for (let i = 0; i < 40; i++) {
    const list = await (await fetch(`http://127.0.0.1:${cfg.port}/json`)).json();
    const page = list.find((p) => p.type === "page" && p.title === title);
    if (page) {
      const ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r));
      let id = 0; const waiting = new Map();
      ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d.result); waiting.delete(d.id); };
      const call = (method, params = {}) => new Promise((res) => { const i = ++id; waiting.set(i, res); ws.send(JSON.stringify({ id: i, method, params })); });
      return makePage(call);
    }
    await sleep(500);
  }
  throw new Error("no window called " + title);
}

function makePage(call) {
  const run = async (js) => {
    const r = await call("Runtime.evaluate", { expression: `(async()=>{const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));const q=(s)=>document.querySelector(s);const inv=window.__TAURI__.core.invoke;${js}})()`, awaitPromise: true, returnByValue: true });
    if (r?.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? "script error");
    return r?.result?.value;
  };
  let at = { x: 640, y: 400 };
  const overlay = () => run(`if(!q('#demoCur')){const c=document.createElement('div');c.id='demoCur';c.style.cssText='position:fixed;z-index:2147483647;pointer-events:none;width:22px;height:22px;margin:-11px 0 0 -11px;border-radius:50%;border:2px solid #fff;background:rgba(255,90,54,.55);box-shadow:0 0 8px rgba(0,0,0,.6);left:${at.x}px;top:${at.y}px';document.body.append(c);}`);
  // an element by CSS selector, or "selector|visible text"
  const find = async (target) => {
    const [sel, text] = target.split("|");
    for (let i = 0; i < 40; i++) {
      const p = await run(`const all=[...document.querySelectorAll(${JSON.stringify(sel)})].filter(e=>e.getClientRects().length);const t=${JSON.stringify(text ?? null)};const e=t===null?all[0]:(all.find(e=>e.textContent.trim()===t)||all.find(e=>e.textContent.includes(t)));if(!e)return null;e.scrollIntoView({block:'nearest'});const r=e.getBoundingClientRect();return {x:r.left+Math.min(r.width/2,260),y:r.top+r.height/2}`);
      if (p) return p;
      await sleep(250);
    }
    throw new Error("not found: " + target);
  };
  const mouse = (type, p, extra = {}) => call("Input.dispatchMouseEvent", { type, x: p.x, y: p.y, button: "left", ...extra });
  const move = async (p, down = false) => {
    await overlay();
    const from = at, steps = 12;
    for (let i = 1; i <= steps; i++) {
      const k = i / steps, e = k * k * (3 - 2 * k), q = { x: from.x + (p.x - from.x) * e, y: from.y + (p.y - from.y) * e };
      await mouse("mouseMoved", q, down ? { buttons: 1 } : { button: "none" });
      await run(`const c=q('#demoCur');if(c){c.style.left='${q.x}px';c.style.top='${q.y}px'}`);
      await sleep(30);
    }
    at = p;
  };
  const page = {
    run, call,
    wait: sleep,
    go: async (hash, ms = 1800) => { await run(`location.hash=${JSON.stringify(hash)};`); await sleep(ms); },
    click: async (target, ms = 900) => { const p = await find(target); await move(p); await mouse("mousePressed", p, { clickCount: 1 }); await sleep(80); await mouse("mouseReleased", p, { clickCount: 1 }); await sleep(ms); },
    hover: async (target, ms = 700) => { await move(await find(target)); await sleep(ms); },
    drag: async (a, b, ms = 600) => { await move(a); await mouse("mousePressed", a, { clickCount: 1 }); await move(b, true); await mouse("mouseReleased", b, { clickCount: 1 }); await sleep(ms); },
    type: async (target, text, ms = 600) => { await page.click(target, 200); for (const ch of text) { await call("Input.insertText", { text: ch }); await sleep(35); } await sleep(ms); },
    choose: async (target, value, ms = 900) => { await page.hover(target, 300); await run(`const e=q(${JSON.stringify(target)});e.value=${JSON.stringify(value)};e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}));`); await sleep(ms); },
    key: async (key, code, vk, modifiers = 0, ms = 700) => { for (const type of ["keyDown", "keyUp"]) await call("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode: vk, modifiers }); await sleep(ms); },
    scroll: async (dy, ms = 900) => { for (let i = 0; i < 10; i++) { await call("Input.dispatchMouseEvent", { type: "mouseWheel", x: at.x, y: at.y, deltaX: 0, deltaY: dy / 10 }); await sleep(60); } await sleep(ms); },
    rect: (sel) => run(`const r=q(${JSON.stringify(sel)}).getBoundingClientRect();return {x:r.left,y:r.top,w:r.width,h:r.height}`),
    caption: (text) => run(`let c=q('#demoCap');if(!c){c=document.createElement('div');c.id='demoCap';c.dir='ltr';c.style.cssText='position:fixed;z-index:2147483646;left:50%;bottom:14px;transform:translateX(-50%);pointer-events:none;background:rgba(10,12,16,.92);color:#fff;font:600 17px Segoe UI;padding:9px 18px;border-radius:10px;border:1px solid #ff5a36;white-space:nowrap';document.body.append(c);}c.textContent=${JSON.stringify(text)};`),
    clean: () => run(`document.querySelectorAll('#demoCap,#demoCur,.toast').forEach(e=>e.remove())`),
  };
  return page;
}

async function film(name, page, width, body) {
  const dir = path.join(cfg.work, "frames", name); fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true });
  const frames = []; let live = true;
  const camera = (async () => {
    while (live) {
      const t = Date.now(), r = await page.call("Page.captureScreenshot", { format: "jpeg", quality: 90 });
      if (r?.data) { const f = path.join(dir, `${String(frames.length).padStart(5, "0")}.jpg`); fs.writeFileSync(f, Buffer.from(r.data, "base64")); frames.push({ f, t }); }
      await sleep(Math.max(0, 100 - (Date.now() - t)));
    }
  })();
  let error = null;
  try { await body(page); await sleep(1200); } catch (e) { error = e; }
  live = false; await camera; await page.clean().catch(() => {});
  if (error) { console.log("FAIL", name, "::", error.message.split("\n")[0]); return false; }
  const list = path.join(dir, "list.txt");
  fs.writeFileSync(list, frames.map((x, i) => `file '${x.f.replace(/\\/g, "/")}'\nduration ${(((frames[i + 1]?.t ?? x.t + 1500) - x.t) / 1000).toFixed(3)}`).join("\n") + `\nfile '${frames.at(-1).f.replace(/\\/g, "/")}'\n`);
  const ff = (...a) => execFileSync(cfg.ffmpeg, ["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", list, ...a]);
  ff("-vf", `fps=8,scale=${width}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle`, "-loop", "0", path.join(cfg.out, `${name}.gif`));
  ff("-vf", "fps=20,scale=1280:800:force_original_aspect_ratio=decrease,pad=1280:800:(ow-iw)/2:(oh-ih)/2:color=0x0b0d11,format=yuv420p", "-c:v", "libx264", "-crf", "26", path.join(cfg.work, `${name}.mp4`));
  console.log("PASS", name, `${(fs.statSync(path.join(cfg.out, `${name}.gif`)).size / 1048576).toFixed(1)} MB`);
  return true;
}

const { scenarios } = await import("./scenarios.mjs");
const main = await connect("AnyRec");
await main.call("Emulation.setDeviceMetricsOverride", { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
const done = []; let failed = 0;
for (const s of scenarios(cfg)) {
  if (only.length && !only.includes(s.name)) continue;
  try {
    await main.run(`document.querySelectorAll('.pmenu,.modal,.overlay-modal').forEach(e=>e.remove());location.hash='#/record';await sleep(500);location.reload();`).catch(() => {});
    await sleep(2500);
    await s.setup?.(main);
    const page = s.window ? await connect(s.window) : main;
    if (await film(s.name, page, s.width ?? 960, s.run)) done.push(s.name); else failed++;
    await s.after?.(main);
  } catch (e) { failed++; console.log("FAIL", s.name, "::", e.message.split("\n")[0]); }
}
if (!only.length && done.length) {
  const list = path.join(cfg.work, "tour.txt");
  fs.writeFileSync(list, done.map((n) => `file '${path.join(cfg.work, n + ".mp4").replace(/\\/g, "/")}'`).join("\n"));
  execFileSync(cfg.ffmpeg, ["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", list, "-c", "copy", "-movflags", "+faststart", path.join(cfg.out, "anyrec-tour.mp4")]);
}
console.log(`${done.length} scenario(s) filmed, ${failed} failed`);
process.exit(failed ? 1 : 0);
