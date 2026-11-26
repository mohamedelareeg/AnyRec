// CHANGELOG.md helper.
//   node scripts/changelog.mjs add 1.2.3     add a section from the commits since the last tag (keeps a hand-written one)
//   node scripts/changelog.mjs notes 1.2.3   print that section, for the release description
import { readFileSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";

const [cmd, version] = process.argv.slice(2);
const parts = readFileSync("CHANGELOG.md", "utf8").replace(/\r/g, "").split(/^(?=## )/m);
const mine = parts.find((p) => p.startsWith(`## ${version} `) || p.startsWith(`## ${version}\n`));
if (cmd === "notes") console.log(mine ? mine.split("\n").slice(1).join("\n").trim() : `AnyRec ${version}`);
else if (cmd === "add" && !mine) {
  const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();
  const last = git("tag", "--list", "v*", "--sort=-v:refname").split("\n")[0];
  const subjects = git("log", "--no-merges", "--format=%s", last ? `${last}..HEAD` : "HEAD").split("\n").filter((s) => s && !/^release /i.test(s));
  const section = `## ${version} - ${new Date().toISOString().slice(0, 10)}\n\n${subjects.map((s) => `- ${s}`).join("\n") || "- Maintenance release"}\n\n`;
  parts.splice(1, 0, section);
  writeFileSync("CHANGELOG.md", parts.join(""));
}
