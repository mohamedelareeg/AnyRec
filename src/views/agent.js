// AI Studio: chat with the producer agent. Left: chats. Centre: conversation and composer. Right: plan and storyboard.
import { api, settings, saveSettings } from "../api.js";
import { toast, $, $$, icon, esc, confirmDialog } from "../ui.js";
import { onLeave } from "../main.js";
import { projectFromFilm } from "../studio/fromfilm.js";
import { markdown } from "./agent-md.js";
import { filesPanel } from "./agent-files.js";

const MODEL_NAMES = { "claude-opus-5-5": "Claude Opus 5.5", "claude-sonnet-5-5": "Claude Sonnet 5.5", "claude-haiku-5-5": "Claude Haiku 5.5" };
const TOOL_NAMES = {
  "studio.capabilities": "Check what is connected", "film.script": "Prepare the film", "film.start": "Start a film", "film.status": "Check the film", "film.wait": "Wait for the film",
  "media.list": "Look through your library", "media.delete": "Move recordings to the Recycle Bin", "footage.analyze": "Analyse footage", "footage.cut": "Cut footage",
  "studio.projects": "List Studio projects", "task.create": "Plan tasks", "task.list": "Check tasks", "task.get": "Read a task", "task.claim": "Take a task", "task.submit": "Report on a task", "agent_delegate": "Call helpers", "agent.delegate": "Call helpers", "automation.list": "List automations", "automation.propose": "Suggest an automation", "world.query": "Check the app's state", "rule.load": "Read a project rule", "files.list": "List files", "files.search": "Search files", "files.read": "Read a file", "files.propose_edit": "Propose an edit", "files.propose_file": "Propose a file", "files.propose_command": "Propose a command", "files.changes": "Check proposed changes", "agent.list": "List agents", "agent.propose": "Suggest an agent", "skill.load": "Load a skill", "skill.read": "Read a skill file", "skill.propose": "Suggest a skill", "rule.list": "Read your rules", "rule.propose": "Suggest a rule", "capability.search": "Find a capability", "capability.get": "Read a capability", "social.list": "Read the publishing calendar", "social.schedule": "Schedule a post", "app.info": "Read app information",
};
const IDEAS = ["Make a 30-second product intro from the files I attach", "Write a three-shot script about our new feature, then prepare the film", "Find the silent and frozen parts in my latest recording"];
const FILE_TYPES = ["png", "jpg", "jpeg", "webp", "bmp", "mp4", "mov", "mkv", "avi", "webm", "m4v", "mp3", "wav", "m4a", "aac", "flac", "ogg"];

export async function renderAgent(el) {
  el.classList.add("view-studio");
  let chat = sessionStorage.getItem("agentChat") || null, session = null, busy = false, alive = true, files = [];
  let live = null, approvals = new Map(), filmId = null, film = null, filmTimer = null, unlisten = null, frame = 0, info = null, status = null;
  onLeave(() => { alive = false; clearTimeout(filmTimer); cancelAnimationFrame(frame); unlisten?.(); removeEventListener("keydown", onKey); });

  el.innerHTML = `<div class="ag">
    <aside class="ag-side"><button class="btn pri" id="agNew">${icon("plus", 15)} <span>New chat</span></button><div class="ag-tabs"><button class="on" data-tab="chats">Chats</button><button data-tab="files">Files</button></div><div id="agList" class="ag-list"></div><div id="agTree" class="ag-tree" hidden></div></aside>
    <section class="ag-main">
      <div class="ag-editor" id="agEditor" hidden></div>
      <div class="ag-scroll" id="agScroll"><div class="ag-thread" id="agThread" aria-live="polite"></div></div>
      <div class="ag-composer">
        <div id="agBanner"></div>
        <div class="ag-box">
          <div class="ag-files" id="agFiles"></div>
          <textarea id="agInput" rows="1" dir="auto" placeholder="Describe the video you want…" aria-label="Message"></textarea>
          <div class="ag-bar">
            <button class="ibtn" id="agAttach" title="Attach pictures, videos or audio">${icon("plus", 17)}</button>
            <button class="ibtn" id="agWs" title="Open a workspace folder">${icon("folder", 17)}</button>
            <select class="sel" id="agMode" title="How much the agent may do without asking"></select>
            <select class="sel" id="agWho" title="Which agent answers. Fixed for the chat."></select>
            <select class="sel" id="agModel" title="Model"></select>
            <select class="sel" id="agEffort" title="Thinking effort"><option value="low">Fast</option><option value="medium">Balanced</option><option value="high">Thorough</option></select>
            <span class="sp"></span><span class="mut" id="agCost"></span>
            <button class="ag-send" id="agSend" title="Send (Enter)"></button>
          </div>
        </div>
        <div class="ag-hint">Enter to send · Shift+Enter for a new line · Esc to stop</div>
      </div>
    </section>
    <aside class="ag-right" id="agRight" hidden></aside></div>`;
  const thread = $("#agThread", el), scroller = $("#agScroll", el), input = $("#agInput", el);

  // ---------------------------------------------------------------- rendering
  const nearBottom = () => scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 80;
  const follow = (was) => { if (was) scroller.scrollTop = scroller.scrollHeight; };
  const pretty = (v) => { try { return JSON.stringify(typeof v === "string" ? JSON.parse(v) : v, null, 2); } catch { return String(v ?? ""); } };
  const summary = (name, input) => { const i = input || {}; return i.title || i.idea || (i.path ? String(i.path).split(/[\\/]/).pop() : "") || (i.shots ? `${i.shots.length} shots` : ""); };
  const toolCard = ({ name, input, output, ok, ms, running, raw }) => `<details class="ag-tool ${running ? "run" : ok ? "ok" : "bad"}"><summary>
      <span class="ag-dot">${running ? '<i class="spin sm"></i>' : icon(ok ? "check" : "warn", 14)}</span><b>${esc(TOOL_NAMES[name] || name)}</b><small>${esc(summary(name, input))}</small>
      <span class="sp"></span><small>${running ? "working" : ok ? `${((ms || 0) / 1000).toFixed(1)} s` : "not done"}</small></summary>
      <div class="ag-io"><small>Input</small><pre dir="ltr">${esc(running ? raw || "" : pretty(input))}</pre>${running ? "" : `<small>Result</small><pre dir="ltr">${esc(pretty(output))}</pre>`}</div></details>`;
  function itemHtml(x) {
    if (x.kind === "user") return `<div class="ag-user"><div dir="auto">${esc(x.text)}</div>${(x.files || []).map((f) => `<span class="ag-chip">${esc(f.id)} · ${esc(f.name)}</span>`).join("")}</div>`;
    if (x.kind === "assistant") return `<div class="ag-ai">${markdown(x.text)}<button class="ag-copy" data-copy="${esc(x.text)}" title="Copy reply">Copy</button></div>`;
    if (x.kind === "thinking") return `<details class="ag-think"><summary>Thought for ${Math.max(1, x.seconds || 0)} s</summary><div dir="auto">${markdown(x.text)}</div></details>`;
    if (x.kind === "tool") return toolCard(x);
    if (x.kind === "error") return `<div class="ag-err">${icon("warn", 15)}<span dir="auto">${esc(x.text)}</span></div>`;
    return `<div class="ag-note">${esc(x.text)}</div>`;
  }
  function emptyHtml() {
    return `<div class="ag-empty">${icon("sparkles", 34)}<h1>What are we making?</h1>
      <p class="mut">Describe a video, attach your pictures, clips or voice, and the agent plans it, prepares the film and waits for your approval before producing it.</p>
      <div class="ag-ideas">${IDEAS.map((t) => `<button data-idea="${esc(t)}">${esc(t)}</button>`).join("")}</div></div>`;
  }
  function drawThread() {
    const items = session?.timeline || [];
    const again = !busy && chat && items.some((x) => x.kind === "user") ? `<div class="ag-again"><button class="btn sm" data-again="retry" title="Take back the last reply and ask again. What its tools already did stays done.">Retry reply</button><button class="btn sm" data-again="edit">Edit last message</button></div>` : "";
    thread.innerHTML = items.length || busy ? items.map(itemHtml).join("") + '<div id="agLive"></div>' + again : emptyHtml();
    $$("[data-again]", thread).forEach((b) => (b.onclick = () => takeBack(b.dataset.again === "retry")));
    $$("[data-idea]", thread).forEach((b) => (b.onclick = () => { input.value = b.dataset.idea; grow(); input.focus(); }));
    drawLive(); scroller.scrollTop = scroller.scrollHeight;
  }
  function drawLive() {
    const box = $("#agLive", thread); if (!box) return;
    if (!busy) { box.innerHTML = ""; return; }
    const was = nearBottom();
    const openThink = box.querySelector(".ag-think")?.open ?? true;
    let h = "";
    if (live?.thinking) h += `<details class="ag-think live" ${openThink ? "open" : ""}><summary><i class="spin sm"></i> Thinking… ${Math.round((Date.now() - live.since) / 1000)} s</summary><div dir="auto">${markdown(live.thinking)}</div></details>`;
    if (live?.text) h += `<div class="ag-ai live">${markdown(live.text).replace(/((?:<\/(?:p|li|h4|code|pre|ul|ol)>)+)$/, '<span class="ag-caret"></span>$1')}</div>`;
    for (const t of live?.tools || []) h += toolCard({ name: t.name, input: {}, raw: t.raw, running: true });
    for (const [name, state] of Object.entries(live?.helpers || {})) h += `<div class="ag-note">${state === "working" ? '<i class="spin sm"></i> ' : ""}Helper ${esc(name)}: ${esc(state)}</div>`;
    for (const a of approvals.values()) h += `<div class="ag-approve"><b>${esc(TOOL_NAMES[a.tool] || a.tool)}</b><p class="mut">${esc(a.reason)}</p><pre dir="ltr">${esc(pretty(a.args))}</pre><div class="row gap"><button class="btn pri sm" data-yes="${esc(a.id)}">Approve</button><button class="btn sm" data-no="${esc(a.id)}">Reject</button></div></div>`;
    if (!h) h = `<div class="ag-wait"><i class="spin sm"></i> Working…</div>`;
    box.innerHTML = h;
    $$("[data-yes],[data-no]", box).forEach((b) => (b.onclick = async () => { b.disabled = true; try { await api.aiApprove(b.dataset.yes || b.dataset.no, !!b.dataset.yes); } catch (e) { toast(String(e), "err"); } }));
    follow(was);
  }
  const paint = () => { if (!frame) frame = requestAnimationFrame(() => { frame = 0; drawLive(); }); };

  let ws = { root: null, changes: [] };
  async function loadWorkspace() { const next = await api.workspaceView(); if (!alive) return; const changed = JSON.stringify(next) !== JSON.stringify(ws); ws = next; $("#agWs", el).classList.toggle("on", !!ws.root); if (changed) drawRight(); }
  const diff = (c) => {
    const lines = (t, k) => String(t ?? "").replace(/\r/g, "").split("\n").map((l) => `<div class="${k}">${k === "del" ? "-" : "+"} ${esc(l)}</div>`).join("");
    if (c.kind === "command") return `<pre class="wsdiff" dir="ltr">${esc(c.command)}</pre>${c.output ? `<details><summary>Output</summary><pre class="wsdiff" dir="ltr">${esc(c.output)}</pre></details>` : ""}`;
    return `<pre class="wsdiff" dir="ltr">${c.kind === "edit" ? lines(c.old, "del") : ""}${lines(c.new, "add")}</pre>`;
  };
  function workspaceHtml() {
    if (!ws.root) return "";
    const list = ws.changes.slice().reverse().slice(0, 15);
    return `<div class="grp">Workspace</div><small class="mut wsroot" dir="ltr">${esc(ws.root)}</small><small class="mut">The agent can read files here; what it reads is sent to the model.</small><button class="btn sm" id="wsClose">Close folder</button>
      ${list.map((c) => `<div class="wschg ${esc(c.state)}" data-chg="${esc(c.id)}"><b dir="ltr">${c.kind === "command" ? "Command" : esc(c.path)}</b> <em>${c.kind === "file" ? (c.replaces ? "rewrites the file · " : "new file · ") : ""}${esc(c.state)}</em><small dir="auto">${esc(c.why || "")}</small>${diff(c)}
        <div class="row gap">${c.state === "pending" ? `<button class="btn pri sm" data-act="apply">${c.kind === "command" ? "Run" : "Apply"}</button><button class="btn sm" data-act="reject">Reject</button>` : c.state === "applied" && c.kind !== "command" ? '<button class="btn sm" data-act="undo">Undo</button>' : ""}</div></div>`).join("")}`;
  }
  function bindWorkspace(side) {
    $("#wsClose", side)?.addEventListener("click", async () => { await api.workspaceOpen(""); await loadWorkspace(); panel.refresh(); });
    $$("[data-chg]", side).forEach((d) => $$("[data-act]", d).forEach((b) => (b.onclick = async () => { b.disabled = true; try { await api.workspaceDecide(d.dataset.chg, b.dataset.act); } catch (e) { toast(String(e), "err"); } await loadWorkspace(); panel.refresh(); })));
  }

  function drawRight() {
    const side = $("#agRight", el), plan = session?.plan || [];
    side.hidden = !plan.length && !film && !ws.root; if (side.hidden) return;
    const res = film?.result, shots = film?.plan?.shots || [];
    const media = (i) => film?.input?.media?.[i]?.visual;
    side.innerHTML = `${plan.length ? `<div class="grp">Plan</div><ul class="ag-plan">${plan.map((s) => `<li class="${esc(s.status)}"><i></i><span dir="auto">${esc(s.title)}</span></li>`).join("")}</ul>` : ""}
      ${film ? `<div class="grp">Storyboard · ${esc(String(film.state).replace("_", " "))}</div>
        ${film.steps?.length ? `<div class="fsteps">${film.steps.map((s) => `<span class="fs ${esc(s.state)}">${esc(s.name)}</span>`).join("")}</div>` : ""}
        ${film.error ? `<div class="ag-err">${esc(film.error)}</div>` : ""}
        ${film.plan ? `<h4 dir="auto">${esc(film.plan.title)}</h4>` : ""}
        ${shots.map((s, i) => { const p = res?.stills?.[i]?.path || media(i); return `<div class="ag-shot">${p && /\.(png|jpe?g|webp|bmp)$/i.test(p) && res ? `<img src="${esc(api.srcPath(p))}" alt="">` : `<div class="ag-ph">${icon("film", 18)}</div>`}<div><b>Shot ${i + 1}</b> <small>${s.seconds} s</small><p dir="auto">${esc(s.narration || "No narration")}</p><small dir="auto">${esc(media(i) ? media(i).split(/[\\/]/).pop() : s.visual_prompt)}</small></div></div>`; }).join("")}
        ${film.approval ? `<div class="row gap"><button class="btn pri" id="agOk">Approve and produce</button><button class="btn" id="agNo">Reject</button></div>` : ""}
        ${res?.out ? `<video controls preload="metadata" src="${esc(api.srcPath(res.out))}"></video>
          ${res.qa ? `<div class="fqa ${res.qa.passed ? "ok" : "bad"}">Quality check ${res.qa.passed ? "passed" : "found issues: " + esc(res.qa.issues.join("; "))}</div>` : ""}
          <div class="row gap wrap"><button class="btn pri sm" id="agStudio">Open in Studio</button><button class="btn sm" id="agFolder">Show in folder</button></div>` : ""}` : ""}${workspaceHtml()}`;
    bindWorkspace(side);
    $("#agOk", side)?.addEventListener("click", () => decide(true));
    $("#agNo", side)?.addEventListener("click", () => decide(false));
    $("#agStudio", side)?.addEventListener("click", async () => { try { const p = projectFromFilm(res); await api.studioSave(p.id, p); sessionStorage.setItem("studioOpen", p.id); location.hash = "#/studio"; } catch (e) { toast(String(e), "err"); } });
    $("#agFolder", side)?.addEventListener("click", () => api.openPath?.(res.out.replace(/[^\\/]+$/, "")));
  }
  async function decide(ok) { try { await api.filmDecide(filmId, film.approval.id, ok); await watchFilm(filmId); } catch (e) { toast(String(e), "err"); } }
  async function watchFilm(id) {
    filmId = id; clearTimeout(filmTimer);
    const next = await api.filmStatus(id); if (!alive || filmId !== id) return;
    const changed = JSON.stringify([next.state, next.steps, next.approval, !!next.result]) !== JSON.stringify([film?.state, film?.steps, film?.approval, !!film?.result]) || !film;
    film = next.error === "unknown run" ? null : next; if (changed) drawRight();
    if (film && ["running", "pending", "waiting_approval"].includes(film.state)) filmTimer = setTimeout(() => watchFilm(id).catch(() => {}), 1500);
  }
  const findFilm = (items) => { for (let i = items.length - 1; i >= 0; i--) { const x = items[i]; if (x.kind === "tool" && x.ok && /^film\./.test(x.name)) { try { const id = JSON.parse(x.output).runId || x.input?.runId; if (id) return id; } catch { if (x.input?.runId) return x.input.runId; } } } return null; };

  // ---------------------------------------------------------------- composer
  function grow() { input.style.height = "auto"; input.style.height = `${Math.min(200, input.scrollHeight)}px`; syncSend(); }
  function syncSend() {
    const b = $("#agSend", el);
    b.classList.toggle("stop", busy); b.title = busy ? "Stop (Esc)" : "Send (Enter)";
    b.innerHTML = busy ? '<i class="ag-sq"></i>' : icon("right", 17);
    b.disabled = !busy && (!picked()?.ready || !picked().priced || (!input.value.trim() && !files.length));
    $("#agCost", el).textContent = session?.tokens ? `${Math.round(session.tokens / 1000)}k tokens${session.usd ? ` · $${session.usd.toFixed(3)}` : ""}` : "";
  }
  function drawFiles() {
    $("#agFiles", el).innerHTML = files.map((f, i) => `<span class="ag-chip">${esc(f.split(/[\\/]/).pop())}<button data-rf="${i}" title="Remove">×</button></span>`).join("");
    $$("[data-rf]", el).forEach((b) => (b.onclick = () => { files.splice(+b.dataset.rf, 1); drawFiles(); }));
    syncSend();
  }
  function drawBanner() {
    const b = $("#agBanner", el);
    if (!picked()?.ready) b.innerHTML = `<div class="ag-banner"><span>Connect a model before the agent can chat.</span><button class="btn pri sm" data-sec="models">Connect a model</button><button class="btn sm" data-sec="films">Make a film without AI</button></div>`;
    else if (!picked().priced) b.innerHTML = `<div class="ag-banner"><span>Enter the price of this model to use it. Without a price, spend caps cannot protect you.</span><button class="btn sm" data-sec="models">Set prices</button></div>`;
    else if (status?.policy.mode === "assistant") b.innerHTML = `<div class="ag-banner"><span>Read-only mode: the agent can look and advise, but not create or change anything.</span></div>`;
    else b.innerHTML = "";
    $$("[data-sec]", b).forEach((x) => (x.onclick = () => { sessionStorage.setItem("setsec", x.dataset.sec); location.hash = "#/settings"; }));
  }
  async function submit() {
    if (busy) return api.agentStop(chat);
    const text = input.value.trim(); if (!picked()?.ready || !picked().priced || (!text && !files.length)) return;
    const sent = files.slice();
    panel.hide();
    busy = true; live = null; session ??= { timeline: [] }; syncSend();
    if (!session.timeline.length) drawThread();
    try {
      chat = await api.agentSend(chat, text, sent, $("#agModel", el).value, $("#agEffort", el).value, $("#agWho", el).value);
      sessionStorage.setItem("agentChat", chat); input.value = ""; files = []; drawFiles(); grow();
    } catch (e) { busy = false; toast(String(e), "err"); drawThread(); syncSend(); }
  }

  // ---------------------------------------------------------------- events from the agent
  function onEvent(e) {
    if (!alive) return;
    if (chat && e.chat !== chat) { if (e.type === "done") drawList(); return; }
    chat ??= e.chat;
    if (e.type === "item") { session ??= { timeline: [] }; session.timeline.push(e.item); const was = nearBottom(); const slot = $("#agLive", thread);
      if (!slot) drawThread(); else { slot.insertAdjacentHTML("beforebegin", itemHtml(e.item)); if (e.item.kind === "thinking" && live) live.thinking = ""; if (e.item.kind === "assistant" && live) live.text = ""; if (e.item.kind === "tool" && live) live.tools = live.tools.filter((t) => t.id !== e.item.id); paint(); follow(was); }
      if (e.item.kind === "tool" && String(e.item.name).startsWith("files.")) loadWorkspace().catch(() => {});
      const f = findFilm([e.item]); if (f) watchFilm(f).catch(() => {}); }
    else if (e.type === "turn_start") { busy = true; live = { thinking: "", text: "", tools: [], since: Date.now() }; syncSend(); paint(); }
    else if (e.type === "thinking" && live) { live.thinking += e.delta; paint(); }
    else if (e.type === "text" && live) { live.text += e.delta; paint(); }
    else if (e.type === "tool_start" && live) { if (e.name !== "plan_update") live.tools.push({ id: e.id, name: e.name, raw: "" }); paint(); }
    else if (e.type === "tool_input" && live) { const t = live.tools.find((x) => x.id === e.id); if (t) { t.raw += e.delta; paint(); } }
    else if (e.type === "helper" && live) { live.helpers = { ...(live.helpers || {}), [e.agent]: e.status }; paint(); }
    else if (e.type === "approval") { approvals.set(e.id, e); paint(); }
    else if (e.type === "approval_done") { approvals.delete(e.id); paint(); }
    else if (e.type === "plan") { session ??= { timeline: [] }; session.plan = e.steps; drawRight(); }
    else if (e.type === "usage") { if (session) { session.usd = e.usd; session.tokens = e.tokens; } syncSend(); }
    else if (e.type === "done") { busy = false; live = null; approvals.clear(); open(chat).catch(() => {}); drawList(); }
  }

  async function drawList() {
    const list = await api.agentSessions(); if (!alive) return;
    $("#agList", el).innerHTML = list.map((s) => `<div class="ag-item ${s.id === chat ? "on" : ""}" data-chat="${esc(s.id)}"><span dir="auto">${esc(s.title)}</span><button data-del="${esc(s.id)}" title="Delete chat">${icon("trash", 13)}</button></div>`).join("");
    $$("[data-chat]", el).forEach((d) => (d.onclick = (ev) => { if (ev.target.closest("[data-del]")) return; panel.hide(); open(d.dataset.chat); }));
    $$("[data-del]", el).forEach((b) => (b.onclick = async () => { if (await confirmDialog("Delete chat?", "The conversation is removed. Films and files it made are kept.")) { await api.agentDelete(b.dataset.del); if (chat === b.dataset.del) open(null); drawList(); } }));
  }
  async function open(id) {
    clearTimeout(filmTimer); film = null; filmId = null; approvals.clear(); live = null;
    const got = id ? await api.agentGet(id) : null; if (!alive) return;
    session = got?.session || null; chat = session ? id : null; busy = !!got?.running;
    if (chat) sessionStorage.setItem("agentChat", chat); else sessionStorage.removeItem("agentChat");
    drawThread(); drawRight(); syncSend(); drawList();
    const who = $("#agWho", el); who.value = session?.agent || ""; who.disabled = !!session?.messages?.length;
    const f = findFilm(session?.timeline || []); if (f) watchFilm(f).catch(() => {});
  }
  async function takeBack(resend) {
    if (busy || !chat) return;
    if (resend && (!picked()?.ready || !picked().priced)) return toast("Connect a model first", "err");
    try {
      const got = await api.agentRewind(chat);
      await open(chat);
      // the text goes back into the box first, so it is never lost
      input.value = got.text; files = got.files; drawFiles(); grow(); input.focus();
      if (resend) await submit();
    } catch (e) { toast(String(e), "err"); }
  }
  function onKey(e) { if (e.key === "Escape" && busy && !document.querySelector(".overlay")) api.agentStop(chat); }

  function picked() { return info?.models.find((m) => m.ref === $("#agModel", el).value); }
  $("#agNew", el).onclick = () => { panel.hide(); open(null); input.focus(); };
  $("#agSend", el).onclick = submit;
  const panel = filesPanel({ tree: $("#agTree", el), editor: $("#agEditor", el), chat: scroller, input, onMention: (t) => { input.value = `${input.value}${input.value && !/\s$/.test(input.value) ? " " : ""}${t} `; grow(); input.focus(); } });
  $$("[data-tab]", el).forEach((b) => (b.onclick = () => { $$("[data-tab]", el).forEach((x) => x.classList.toggle("on", x === b)); const f = b.dataset.tab === "files"; $("#agTree", el).hidden = !f; $("#agList", el).hidden = f; if (f) panel.refresh().catch((e) => toast(String(e), "err")); }));
  thread.addEventListener("click", (e) => { const b = e.target.closest("[data-copy]"); if (b) navigator.clipboard.writeText(b.dataset.copy).then(() => toast("Copied", "ok"), () => toast("Could not copy", "err")); });
  input.oninput = () => { grow(); panel.suggest(); };
  input.onkeydown = (e) => { if (panel.key(e)) return; if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); if (!busy) submit(); } };
  $("#agAttach", el).onclick = async () => { const f = await api.pickFile([{ name: "Media", extensions: FILE_TYPES }], true); if (!f) return; for (const x of [].concat(f)) { const p = typeof x === "string" ? x : x.path; if (!files.includes(p)) files.push(p); } drawFiles(); };
  addEventListener("keydown", onKey);
  $("#agWs", el).onclick = async () => { try { const f = await api.pickFolder(); if (f) { await api.workspaceOpen(typeof f === "string" ? f : f.path); await loadWorkspace(); await panel.refresh(); } } catch (e) { toast(String(e), "err"); } };

  [info, status] = await Promise.all([api.agentInfo(), api.aiStatus()]);
  if (!alive) return;
  const groups = [...new Set(info.models.map((m) => m.providerName))];
  $("#agModel", el).innerHTML = groups.map((g) => `<optgroup label="${esc(g)}">${info.models.filter((m) => m.providerName === g).map((m) => `<option value="${esc(m.ref)}">${esc(MODEL_NAMES[m.ref] || m.model)}${m.local ? " · local" : ""}</option>`).join("")}</optgroup>`).join("");
  $("#agModel", el).value = [settings.agentModel, info.default, info.models[0]?.ref].find((r) => info.models.some((m) => m.ref === r)) ?? "";
  $("#agEffort", el).value = settings.agentEffort || "medium";
  const profiles = (await api.agentProfiles()).agents.filter((a) => a.enabled); if (!alive) return;
  $("#agWho", el).innerHTML = `<option value="">Producer</option>` + profiles.map((a) => `<option value="${esc(a.name)}">${esc(a.name)}</option>`).join("");
  $("#agModel", el).onchange = (e) => { settings.agentModel = e.target.value; saveSettings("agentModel"); drawBanner(); syncSend(); };
  $("#agEffort", el).onchange = (e) => { settings.agentEffort = e.target.value; saveSettings("agentEffort"); };
  $("#agMode", el).innerHTML = [["assistant", "Read only"], ["approval", "Ask first"], ["supervised", "Supervised"], ["autonomous", "Autonomous"]].map(([k, n]) => `<option value="${k}">${n}</option>`).join("");
  $("#agMode", el).value = status.policy.mode;
  $("#agMode", el).onchange = async (e) => { try { status.policy = { ...status.policy, mode: e.target.value }; await api.aiSetPolicy(status.policy); drawBanner(); } catch (err) { toast(String(err), "err"); } };
  drawBanner();
  unlisten = await api.on("agent-event", onEvent);
  if (!alive) return unlisten();
  await open(chat);
  await loadWorkspace();
  await panel.refresh();
  const draft = sessionStorage.getItem("agentDraft"); // "Create with AI" from the hub
  if (draft) { sessionStorage.removeItem("agentDraft"); if (chat) await open(null); input.value = draft; grow(); }
  input.focus();
}
