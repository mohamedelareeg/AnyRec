// Runtime translation: English strings in the UI are replaced from a dictionary (Arabic), and the page flips to RTL.
// Works on dynamic content too: a MutationObserver translates anything the app renders later.
import { AR } from "./i18n/ar.js";
import { AR_DOCK } from "./i18n/ar-dock.js";
import { AR_AI } from "./i18n/ar-ai.js";

export const LANGS = [["en", "English", "ltr"], ["ar", "العربية", "rtl"]];
let lang = "en";
const DICT = { ...AR, ...AR_DOCK, ...AR_AI };
const arDigits = false; // keep Western digits (common in Arabic software UIs)

const PATTERNS = [
  [/^Step (\d+) of (\d+)$/i, "الخطوة $1 من $2"],
  [/^(\d+) items? · (.+)$/, "$1 عنصر · $2"],
  [/^(.+) free on this drive$/, "$1 متاحة على هذا القرص"],
  [/^(\d+) found$/, "تم العثور على $1"],
  [/^(\d+) clips?$/, "$1 مقاطع"],
  [/^(\d+) keys?$/, "$1 مفاتيح"],
  [/^(\d+) added$/, "تمت إضافة $1"],
  [/^(\d+) seconds?$/, "$1 ثوانٍ"], [/^(\d+) minutes?$/, "$1 دقيقة"], [/^(\d+) hours?$/, "$1 ساعة"],
  [/^(\d+) fps$/, "$1 إطار/ث"],
  [/^(Video|Screenshot|Recording|Image|Audio) · (.+)$/, (m, a, b) => `${DICT[a] ?? a} · ${b.replace(/^Today$/, "اليوم").replace(/^Yesterday$/, "أمس")}`],
  [/^Preset applied: (.+)$/, (m, a) => `تم تطبيق الإعداد: ${DICT[a] ?? a}`],
  [/^Recording ·\s*(.*)$/, "تسجيل · $1"],
  [/^(\d+) overlays?$/, "$1 طبقات"],
  [/^(\d+) recordings?$/, "$1 تسجيلات"],
  [/^Open (.+)$/, (m, a) => (DICT[a] ? `فتح ${DICT[a]}` : null)],
];

function translate(str) {
  const key = str.replace(/\s+/g, " ").trim();
  if (!key || !/[A-Za-z]{2}/.test(key)) return null;
  let out = DICT[key];
  if (out === undefined) for (const [re, rep] of PATTERNS) { if (re.test(key)) { const r = key.replace(re, rep); if (r && r !== key) { out = r; break; } } }
  if (!out) return null;
  const lead = str.match(/^\s*/)[0], trail = str.match(/\s*$/)[0];
  return lead + out + trail;
}

const SKIP = "script,style,canvas,textarea,input,[contenteditable=''],[contenteditable='true'],[contenteditable='plaintext-only'],.notr,.ov,.tc-dots,svg text";
const done = new WeakMap(); // node -> last translated value (so our own writes are not re-processed)

function node(n) {
  if (n.nodeType === 3) {
    const p = n.parentElement; if (!p || p.closest(SKIP)) return;
    const v = n.nodeValue; if (done.get(n) === v) return;
    if (/^\s*\d+\s*[×x]\s*\d+\s*$/.test(v)) { p.style.direction = "ltr"; p.style.unicodeBidi = "isolate"; return; }
    const t = translate(v); if (t && t !== v) { n.nodeValue = t; done.set(n, t); }
  } else if (n.nodeType === 1) {
    if (n.matches?.(SKIP) && n.tagName !== "INPUT" && n.tagName !== "TEXTAREA") return;
    for (const a of ["placeholder", "title", "aria-label"]) { const v = n.getAttribute?.(a); if (v) { const t = translate(v); if (t && t !== v) n.setAttribute(a, t.trim()); } }
    for (const c of n.childNodes) node(c);
  }
}

let pending = new Set(), scheduled = false;
function flush() { scheduled = false; const list = [...pending]; pending = new Set(); for (const n of list) if (n.isConnected) node(n); }
const queue = (n) => { pending.add(n); if (!scheduled) { scheduled = true; queueMicrotask(flush); } };

export function initI18n(l) {
  lang = LANGS.some((x) => x[0] === l) ? l : "en";
  const info = LANGS.find((x) => x[0] === lang);
  document.documentElement.lang = lang; document.documentElement.dir = info[2];
  if (lang === "en") return;
  node(document.body);
  new MutationObserver((muts) => {
    for (const m of muts) {
      if (m.type === "childList") m.addedNodes.forEach((n) => queue(n));
      else if (m.type === "characterData") queue(m.target);
      else if (m.type === "attributes") queue(m.target);
    }
  }).observe(document.documentElement, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ["placeholder", "title", "aria-label"] });
}
export const getLang = () => lang;
/** Translate a string in code (toasts, dialogs). */
export const t = (s) => (lang === "en" ? s : translate(s)?.trim() ?? s);
export { arDigits };
