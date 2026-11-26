// Counts the A30 checklist (docs/anyrec/COVERAGE.md). Fails when a line has no valid status.
import { readFileSync } from "node:fs";
const STATES = ["IMPLEMENTED+VERIFIED", "IMPLEMENTED-UNVERIFIED", "STUBBED", "PLANNED", "OUT-OF-SCOPE"];
const total = Object.fromEntries(STATES.map((s) => [s, 0]));
let area = "", bad = 0; const areas = {};
for (const line of readFileSync("docs/anyrec/COVERAGE.md", "utf8").split(/\r?\n/)) {
  if (line.startsWith("## ")) { area = line.slice(3); areas[area] = { n: 0, verified: 0 }; continue; }
  if (!area || !line.startsWith("| ") || line.startsWith("| Item ")) continue;
  const [, item, state, note] = line.split("|").map((c) => c.trim());
  if (!STATES.includes(state) || (state === "OUT-OF-SCOPE" && !note)) { bad++; console.log(`bad status: ${item} -> ${state || "(none)"}`); continue; }
  total[state]++; areas[area].n++; if (state === "IMPLEMENTED+VERIFIED") areas[area].verified++;
}
const n = Object.values(total).reduce((a, b) => a + b, 0);
for (const [name, a] of Object.entries(areas)) console.log(`${name.padEnd(22)} ${String(a.verified).padStart(3)}/${String(a.n).padEnd(3)} verified`);
console.log(STATES.map((s) => `${s} ${total[s]} (${n ? Math.round((100 * total[s]) / n) : 0}%)`).join(" · "));
console.log(`coverage: ${n} items accounted for, ${bad} invalid`);
process.exit(bad || !n ? 1 : 0);
