// Pure editing logic for the workspace editor: syntax colouring, search and line operations. No DOM, so Node can test it.
// The colouring is a light tokenizer (comments, strings, numbers, keywords, names being called), not a language parser.

export const MAX_COLOUR = 200_000;
const escapeHtml = (s) => s.replace(/[&<>]/g, (c) => (c === "&" ? "&amp;" : c === "<" ? "&lt;" : "&gt;"));
const words = (s) => new Set(s.split(" "));

const JS = words("as async await break case catch class const continue debugger default delete do else enum export extends false finally for from function get if implements import in instanceof interface let new null of return set static super switch this throw true try type typeof undefined var void while with yield");
const RUST = words("as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while");
const PY = words("and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield");
const C = words("auto bool break case catch char class const continue default delete do double else enum explicit extern false final float for func go if import int interface long namespace new null nullptr package private protected public return short signed sizeof static string struct switch template this throw true try typedef union unsigned using var virtual void volatile while");
const SH = words("if then else elif fi for foreach while do done case esac function return param in switch break continue exit begin process end try catch finally throw echo export local");
const DATA = words("true false null yes no on off");

const LANGS = {
  js: { kw: JS, line: ["//"], block: [["/*", "*/"]], quotes: "\"'`" },
  rust: { kw: RUST, line: ["//"], block: [["/*", "*/"]], quotes: "\"" },
  c: { kw: C, line: ["//"], block: [["/*", "*/"]], quotes: "\"'" },
  py: { kw: PY, line: ["#"], block: [['"""', '"""'], ["'''", "'''"]], quotes: "\"'" },
  sh: { kw: SH, line: ["#"], block: [["<#", "#>"]], quotes: "\"'" },
  data: { kw: DATA, line: ["#"], block: [], quotes: "\"'" },
  json: { kw: DATA, line: ["//"], block: [["/*", "*/"]], quotes: "\"" },
  css: { kw: words("important"), line: [], block: [["/*", "*/"]], quotes: "\"'" },
  html: { kw: words(""), line: [], block: [["<!--", "-->"]], quotes: "\"'", tags: true },
  md: { markdown: true },
};
const BY_EXT = { js: "js", mjs: "js", cjs: "js", jsx: "js", ts: "js", tsx: "js", rs: "rust", c: "c", h: "c", cpp: "c", hpp: "c", cc: "c", cs: "c", java: "c", go: "c", kt: "c", swift: "c", php: "c", dart: "c", py: "py", sh: "sh", bash: "sh", ps1: "sh", psm1: "sh", toml: "data", yaml: "data", yml: "data", ini: "data", conf: "data", json: "json", jsonc: "json", css: "css", scss: "css", less: "css", html: "html", htm: "html", xml: "html", svg: "html", vue: "html", md: "md", mdc: "md", markdown: "md" };
export const language = (path) => BY_EXT[String(path).split(".").pop().toLowerCase()] ?? null;

const span = (k, s) => `<span class="tk-${k}">${escapeHtml(s)}</span>`;
function markdownColour(text) {
  let fenced = false;
  return text.split("\n").map((l) => {
    if (/^\s*```/.test(l)) { fenced = !fenced; return span("s", l); }
    if (fenced) return span("s", l);
    if (/^#{1,6}\s/.test(l)) return span("k", l);
    if (/^\s*>/.test(l) || /^---\s*$/.test(l)) return span("c", l);
    return l.split(/(`[^`]*`)/).map((p, i) => (i % 2 ? span("s", p) : escapeHtml(p).replace(/^(\s*)([-*+]|\d+\.)(\s)/, '$1<span class="tk-n">$2</span>$3'))).join("");
  }).join("\n");
}

/** HTML whose text content is exactly `text`. */
export function highlight(text, lang) {
  const L = LANGS[lang];
  if (!L || text.length > MAX_COLOUR) return escapeHtml(text);
  if (L.markdown) return markdownColour(text);
  let out = "", plain = "", i = 0, inTag = false;
  const push = (k, end) => { out += escapeHtml(plain) + span(k, text.slice(i, end)); plain = ""; i = end; };
  const word = /[A-Za-z_$\u0080-￿][\w$\u0080-￿-]*/y, ident = /[A-Za-z_$\u0080-￿][\w$\u0080-￿]*/y, number = /(?:0[xXbBoO][\da-fA-F_]+|\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?)/y;
  while (i < text.length) {
    const c = text[i];
    const block = L.block.find((b) => text.startsWith(b[0], i));
    if (block) { const e = text.indexOf(block[1], i + block[0].length); push(block[0][0] === '"' || block[0][0] === "'" ? "s" : "c", e < 0 ? text.length : e + block[1].length); continue; }
    if (L.line.some((m) => text.startsWith(m, i)) && !(lang === "sh" && i > 0 && !/\s/.test(text[i - 1]))) { const e = text.indexOf("\n", i); push("c", e < 0 ? text.length : e); continue; }
    if (L.tags) {
      if (c === "<" && /[A-Za-z/!]/.test(text[i + 1] ?? "")) { const m = /<\/?[\w:!-]*/y; m.lastIndex = i; m.exec(text); inTag = true; push("k", m.lastIndex); continue; }
      if (inTag && c === ">") { inTag = false; push("k", i + 1); continue; }
      if (!inTag) { plain += c; i++; continue; }
    }
    // a Rust apostrophe is a lifetime unless it closes right away
    const charLit = lang === "rust" && c === "'" && /^'(?:\\.|[^\\'\n])'/.test(text.slice(i, i + 4));
    if (L.quotes.includes(c) || charLit) {
      let j = i + 1;
      while (j < text.length && text[j] !== c && (c === "`" || text[j] !== "\n")) j += text[j] === "\\" ? 2 : 1;
      const end = Math.min(text.length, text[j] === c ? j + 1 : j);
      push(lang === "json" && /^\s*:/.test(text.slice(end, end + 40)) ? "f" : "s", end); continue;
    }
    if (c >= "0" && c <= "9") { number.lastIndex = i; if (number.exec(text)) { push("n", number.lastIndex); continue; } }
    const re = lang === "css" || lang === "data" || lang === "html" ? word : ident;
    re.lastIndex = i;
    const m = re.exec(text);
    if (m) {
      const w = m[0], end = i + w.length, after = text.slice(end, end + 3);
      if (L.kw.has(w)) push("k", end);
      else if ((lang === "css" || lang === "data") && /^\s*[:=]/.test(after)) push("f", end);
      else if (lang === "html" && inTag) push("f", end);
      else if (/^!?\(/.test(after)) push("f", end);
      else { plain += w; i = end; }
      continue;
    }
    plain += c; i++;
  }
  return out + escapeHtml(plain);
}

/** The start of every match, plain text. */
export function findAll(text, query, caseSensitive = false) {
  if (!query) return [];
  const t = caseSensitive ? text : text.toLowerCase(), q = caseSensitive ? query : query.toLowerCase(), out = [];
  for (let i = t.indexOf(q); i >= 0 && out.length < 5000; i = t.indexOf(q, i + q.length)) out.push(i);
  return out;
}
export const lineOf = (text, at) => { let n = 1; for (let i = text.indexOf("\n"); i >= 0 && i < at; i = text.indexOf("\n", i + 1)) n++; return n; };
export const startOfLine = (text, line) => { let at = 0; for (let n = 1; n < line; n++) { const i = text.indexOf("\n", at); if (i < 0) break; at = i + 1; } return at; };

/** The whole lines touched by a selection: [from, to). */
function lines(text, start, end) {
  const from = text.lastIndexOf("\n", start - 1) + 1;
  const last = end > start && text[end - 1] === "\n" ? end - 1 : end;
  const to = text.indexOf("\n", last);
  return [start === 0 ? 0 : from, to < 0 ? text.length : to];
}
const edit = (from, to, insert, start, end) => ({ from, to, insert, start, end });

export function indent(text, start, end, back, unit = "  ") {
  if (!back && start === end) return edit(start, end, unit, start + unit.length, start + unit.length);
  const [from, to] = lines(text, start, end);
  const old = text.slice(from, to).split("\n");
  const next = old.map((l) => (back ? l.replace(new RegExp(`^(\\t| {1,${unit.length}})`), "") : l ? unit + l : l));
  const first = next[0].length - old[0].length, total = next.join("\n").length - (to - from);
  return edit(from, to, next.join("\n"), Math.max(from, start + first), start === end ? Math.max(from, end + first) : end + total);
}
/** Enter keeps the indentation, and opens one more level after a bracket or a colon. */
export function newline(text, start, end, lang, unit = "  ") {
  const from = text.lastIndexOf("\n", start - 1) + 1, before = text.slice(start === 0 ? 0 : from, start);
  let pad = /^[ \t]*/.exec(before)[0];
  const opens = /[{[(]\s*$/.test(before) || (lang === "py" && /:\s*$/.test(before));
  const closes = opens && /^[}\])]/.test(text.slice(end));
  const insert = `\n${pad}${opens ? unit : ""}`;
  return edit(start, end, closes ? `${insert}\n${pad}` : insert, start + insert.length, start + insert.length);
}
/** Comment or uncomment the selected lines; null where the language has no line comment. */
export function toggleComment(text, start, end, lang) {
  const mark = LANGS[lang]?.line?.[0];
  if (!mark || lang === "json") return null;
  const [from, to] = lines(text, start, end);
  const old = text.slice(from, to).split("\n"), used = old.filter((l) => l.trim());
  const off = used.length > 0 && used.every((l) => l.trimStart().startsWith(mark));
  const depth = Math.min(...used.map((l) => /^[ \t]*/.exec(l)[0].length), Infinity);
  const next = old.map((l) => { if (!l.trim()) return l; if (off) { const i = l.indexOf(mark); return l.slice(0, i) + l.slice(i + mark.length).replace(/^ /, ""); } return `${l.slice(0, depth)}${mark} ${l.slice(depth)}`; });
  const out = next.join("\n");
  return edit(from, to, out, from, from + out.length);
}
