// One-command health check: node scripts/smoke.mjs   (or: npm run smoke)
// Runs the fast logic tests, the Rust unit tests, a production web build and a Rust type-check.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";

// make sure rustup's cargo is found even when the shell PATH does not include it
const env = { ...process.env, PATH: `${process.env.PATH}${delimiter}${join(homedir(), ".cargo", "bin")}` };

// tauri-build validates bundled resources, so make sure the ffmpeg placeholder exists (the real binary is only needed to package the installer)
if (!existsSync("src-tauri/bin/ffmpeg.exe")) { mkdirSync("src-tauri/bin", { recursive: true }); writeFileSync("src-tauri/bin/ffmpeg.exe", ""); console.log("note: created an empty src-tauri/bin/ffmpeg.exe placeholder"); }
if (!existsSync("src-tauri/bin/FFMPEG-LICENSE.txt")) writeFileSync("src-tauri/bin/FFMPEG-LICENSE.txt", "placeholder; scripts/get-ffmpeg.ps1 puts the real licence here\n");

const steps = [
  ["Gap scan", "node", ["scripts/gapscan.mjs"]],
  ["A30 coverage", "node", ["scripts/coverage.mjs"]],
  ["Studio engine logic", "node", ["scripts/tests/t_engine.mjs"]],
  ["Editor logic", "node", ["scripts/tests/test_code.mjs"]],
  ["Rust unit tests", "cargo", ["test", "--lib", "--manifest-path", "src-tauri/Cargo.toml"]],
  ["Web build (vite)", "npm", ["run", "build"]],
  ["Rust type-check", "cargo", ["check", "--lib", "--manifest-path", "src-tauri/Cargo.toml"]],
];
const only = process.argv[2]; // e.g. `node scripts/smoke.mjs fast` runs just the tests
const run = only === "fast" ? steps.slice(0, 5) : steps;
let failed = 0;
for (const [name, cmd, args] of run) {
  const t0 = Date.now();
  const r = spawnSync(cmd, args, { stdio: "inherit", shell: process.platform === "win32", env });
  const ok = r.status === 0; if (!ok) failed++;
  console.log(`\n${ok ? "PASS" : "FAIL"}  ${name}  (${((Date.now() - t0) / 1000).toFixed(1)} s)\n`);
}
console.log(failed ? `SMOKE FAILED: ${failed} step(s)` : "SMOKE OK");
process.exit(failed ? 1 : 0);
