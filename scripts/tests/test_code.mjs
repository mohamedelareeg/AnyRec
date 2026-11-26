// Tests of the editor's pure logic: node scripts/tests/test_code.mjs
import assert from "node:assert/strict";
import { highlight, language, findAll, lineOf, startOfLine, indent, newline, toggleComment, MAX_COLOUR } from "../../src/views/code.js";

const plain = (h) => h.replace(/<[^>]*>/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
const apply = (t, e) => t.slice(0, e.from) + e.insert + t.slice(e.to);

// colouring never changes, drops or injects text, for any language or broken input
const samples = ['const a = "<img src=x onerror=1>"; // </span>\n/* open', "fn f<'a>(x: &'a str) -> char { 'x' }\n", 'def f():\n    """doc\n', "# Title\n- `a<b`\n```\n<x>\n", '<div a="1">x &amp; y<!-- c', '{"k": [1, true, "v\\"', "a { color: red; }", "مرحبا = 'نص' # تعليق", "Get-Item $x <# c #>\n\t\"", "\\", ""];
for (const lang of ["js", "rust", "py", "md", "html", "json", "css", "data", "sh", "c", null]) for (const s of samples) {
  const h = highlight(s, lang);
  assert.equal(plain(h), s, `${lang}: ${s}`);
  assert.ok(!/<(?!\/?span)/.test(h), `${lang} injects: ${h}`);
}
let seed = 7; const alphabet = "ab1 \n\"'`/*#<>&-!{}()=:.\\";
for (let n = 0; n < 3000; n++) { let s = ""; for (let i = 0; i < 40; i++) { seed = (seed * 48271) % 2147483647; s += alphabet[seed % alphabet.length]; } for (const l of ["js", "rust", "py", "html", "sh", "data"]) assert.equal(plain(highlight(s, l)), s, `${l}: ${JSON.stringify(s)}`); }
assert.match(highlight("const x = 1; // y", "js"), /tk-k">const<.*tk-n">1<.*tk-c">\/\/ y</s);
assert.match(highlight('{"a": "b"}', "json"), /tk-f">"a"<.*tk-s">"b"</s);
assert.match(highlight("fn f<'a>() {}", "rust"), /^<span class="tk-k">fn/);
assert.ok(!highlight("<'a> x", "rust").includes("tk-s"), "a lifetime is not a string");
assert.equal(highlight("const".repeat(MAX_COLOUR), "js").includes("span"), false);
assert.equal(language("src/A.TSX"), "js"); assert.equal(language("x.bin"), null);

assert.deepEqual(findAll("aAa", "a"), [0, 1, 2]); assert.deepEqual(findAll("aAa", "a", true), [0, 2]); assert.deepEqual(findAll("x", ""), []);
assert.equal(lineOf("a\nb\nc", 4), 3); assert.equal(startOfLine("a\nb\nc", 3), 4); assert.equal(startOfLine("a", 9), 0);

let t = "one\ntwo\nthree";
let e = indent(t, 1, 6, false); assert.equal(apply(t, e), "  one\n  two\nthree");
assert.equal(apply("  one\n    two", indent("  one\n    two", 0, 13, true)), "one\n  two");
assert.equal(apply("ab", indent("ab", 1, 1, false)), "a  b");
e = newline("  if (a) {}", 10, 10, "js"); assert.equal(apply("  if (a) {}", e), "  if (a) {\n    \n  }"); assert.equal(e.start, 15);
assert.equal(apply("def f():", newline("def f():", 8, 8, "py")), "def f():\n  ");
assert.equal(apply("    x", newline("    x", 5, 5, "js")), "    x\n    ");
assert.equal(apply("\nx", newline("\nx", 0, 0, "js")), "\n\nx");
t = "  a\n\n    b"; const c = apply(t, toggleComment(t, 0, t.length, "js")); assert.equal(c, "  // a\n\n  //   b");
assert.equal(apply(c, toggleComment(c, 0, c.length, "js")), t);
assert.equal(toggleComment("{}", 0, 0, "json"), null); assert.equal(toggleComment("a", 0, 0, "html"), null);
console.log("editor logic: ok");
