// Gap scanner (fast, no dependencies). P0 findings fail the run; P2 findings are reported as warnings.
// Run: node scripts/gapscan.mjs
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const walk = (d) => readdirSync(d).flatMap((n) => { const p = join(d, n); return statSync(p).isDirectory() ? walk(p) : [p]; });
const files = [...walk("src"), ...walk("src-tauri/src")].filter((f) => /\.(js|rs)$/.test(f));
const read = (f) => readFileSync(f, "utf8").replace(/\r/g, "");
/** Production part of a file: Rust test modules sit at the end of their file. */
const prod = (f) => (f.endsWith(".rs") ? read(f).split("#[cfg(test)]\nmod ")[0] : read(f));
const p0 = [], p2 = [];
const hit = (list, f, re, why) => prod(f).split("\n").forEach((l, i) => { if (re.test(l)) list.push(`${relative(".", f)}:${i + 1}  ${why}`); });

for (const f of files) {
  hit(p0, f, /\b(todo!|unimplemented!)\(|NotImplemented/, "unfinished code path");
  hit(p0, f, /sk-ant-[A-Za-z0-9_-]{20,}|AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{30,}|BEGIN [A-Z ]*PRIVATE KEY/, "secret in source");
  hit(p0, f, /\b(struct|class|fn|function)\s+(Fake|Mock|Dummy|Stub)\w*/, "test double in production code");
  hit(p0, f, /Command::new\("(cmd|cmd\.exe)"\)/, "command shell with arguments from the app");
  hit(p2, f, /\/\/\s*(TODO|FIXME|HACK|XXX)\b/, "marker comment");
}
// every command the UI invokes exists, and every declared command is registered
const rust = files.filter((f) => f.endsWith(".rs")).map(read).join("\n");
const handler = read("src-tauri/src/lib.rs").split("generate_handler![")[1]?.split("]")[0] ?? "";
const registered = new Set(handler.split(",").map((s) => s.trim().split("::").pop()).filter(Boolean));
for (const f of files.filter((x) => x.endsWith(".js"))) for (const m of read(f).matchAll(/\b(?:inv|invoke)\(\s*["'](\w+)["']/g)) if (!registered.has(m[1])) p0.push(`${relative(".", f)}  calls unregistered command ${m[1]}`);
for (const m of rust.matchAll(/#\[tauri::command[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?(?:async\s+)?fn\s+(\w+)/g)) if (!registered.has(m[1])) p0.push(`command ${m[1]} is declared but not registered`);
// web view hardening must stay in place
const csp = JSON.parse(read("src-tauri/tauri.conf.json")).app.security.csp;
if (!csp) p0.push("tauri.conf.json  content security policy is off");
else if (/unsafe-inline/.test(csp["script-src"] ?? "")) p0.push("tauri.conf.json  inline scripts are allowed");

for (const x of p2) console.log("warn  " + x);
for (const x of p0) console.log("P0    " + x);
console.log(`gap scan: ${files.length} files, ${p0.length} P0, ${p2.length} warnings`);
process.exit(p0.length ? 1 : 0);
