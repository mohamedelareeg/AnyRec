// Show, check or set the app version. It lives in five files that must always agree.
//   node scripts/version.mjs                            print the version (fails if the files disagree)
//   node scripts/version.mjs patch|minor|major|1.2.3    set it everywhere and print the new one
import { readFileSync, writeFileSync } from "node:fs";

const read = (f) => readFileSync(f, "utf8");
const FILES = {
  "package.json": /("version":\s*")([^"]+)(")/,
  "package-lock.json": /("name":\s*"anyrec",\s*"version":\s*")([^"]+)(")/g,
  "src-tauri/tauri.conf.json": /("version":\s*")([^"]+)(")/,
  "src-tauri/Cargo.toml": /(\nname = "anyrec"\r?\nversion = ")([^"]+)(")/,
  "src-tauri/Cargo.lock": /(\nname = "anyrec"\r?\nversion = ")([^"]+)(")/,
};
const found = Object.entries(FILES).map(([f, re]) => {
  const m = new RegExp(re.source).exec(read(f));
  if (!m) throw new Error(`no version in ${f}`);
  return [f, m[2]];
});
const current = found[0][1];
const arg = process.argv[2];
if (!arg) {
  const odd = found.filter(([, v]) => v !== current);
  if (odd.length) { console.error(`versions disagree with ${current}: ${odd.map((x) => x.join(" ")).join(", ")}`); process.exit(1); }
  console.log(current);
} else {
  const [a, b, c] = current.split(".").map(Number);
  const next = { major: `${a + 1}.0.0`, minor: `${a}.${b + 1}.0`, patch: `${a}.${b}.${c + 1}` }[arg] ?? arg;
  if (!/^\d+\.\d+\.\d+$/.test(next)) { console.error("use patch, minor, major or x.y.z"); process.exit(1); }
  for (const [f, re] of Object.entries(FILES)) writeFileSync(f, read(f).replace(re, `$1${next}$3`));
  console.log(next);
}
