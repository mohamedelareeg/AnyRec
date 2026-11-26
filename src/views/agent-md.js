// A deliberately small, safe Markdown renderer for chat replies: everything is escaped first, no links or raw HTML.
const escape = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const inline = (s) => s.replace(/`([^`]+)`/g, "<code>$1</code>").replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>").replace(/(^|[^*\w])\*([^*\n]+)\*(?!\w)/g, "$1<i>$2</i>");

export function markdown(text) {
  const out = []; let list = null, code = null, para = [];
  const flush = () => { if (para.length) out.push(`<p dir="auto">${para.join("<br>")}</p>`); para = []; if (list) out.push(`</${list}>`); list = null; };
  for (const raw of escape(text ?? "").split("\n")) {
    if (raw.startsWith("```")) { if (code === null) { flush(); code = []; } else { out.push(`<pre><code>${code.join("\n")}</code></pre>`); code = null; } continue; }
    if (code !== null) { code.push(raw); continue; }
    const h = raw.match(/^(#{1,4})\s+(.*)/), li = raw.match(/^\s*(?:[-*]|(\d+)\.)\s+(.*)/);
    if (h) { flush(); out.push(`<h4 dir="auto">${inline(h[2])}</h4>`); }
    else if (li) { const kind = li[1] ? "ol" : "ul"; if (list !== kind) { flush(); out.push(`<${kind}>`); list = kind; } out.push(`<li dir="auto">${inline(li[2])}</li>`); }
    else if (!raw.trim()) flush();
    else { if (list) flush(); para.push(inline(raw)); }
  }
  if (code !== null) out.push(`<pre><code>${code.join("\n")}</code></pre>`); // still streaming
  flush();
  return out.join("");
}
