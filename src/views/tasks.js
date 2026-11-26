// Tasks: the tree of work with computed progress, checklists with evidence, and everything waiting for the user.
import { api } from "../api.js";
import { $, $$, esc, toast, icon, promptDialog, confirmDialog } from "../ui.js";
import { onLeave } from "../main.js";

const mine = (t) => t.leaf && !["done", "cancelled", "skipped"].includes(t.status) && (t.status === "waiting_approval" || t.status === "waiting_input" || t.status === "failed" || (t.status === "ready" && t.assignee === "user"));

export async function renderTasks(el) {
  let alive = true, timer = null, tab = sessionStorage.getItem("taskTab") || "all", last = "";
  const open = new Set(JSON.parse(sessionStorage.getItem("taskOpen") || "[]"));
  onLeave(() => { alive = false; clearTimeout(timer); });
  el.innerHTML = `<div class="page-h"><div><h1>Tasks</h1><p>Work planned by you, the agent and the app. A task is done only when its checklist is satisfied.</p></div>
      <span class="sp"></span><div class="seg" id="tktab"><button data-tab="all">All</button><button data-tab="inbox">My inbox</button></div></div>
    <div class="tknew"><input class="in" id="tktitle" placeholder="New task" style="width:280px"><textarea class="in" id="tksteps" rows="1" placeholder="Steps, one per line (optional)"></textarea><button class="btn pri" id="tkadd">Add task</button></div>
    <div id="tklist"></div>`;

  const checkHtml = (t, c) => `<div class="tkck">${icon(c.status === "passed" ? "check" : c.status === "failed" ? "warn" : "info", 14)}<div class="grow"><span dir="auto">${esc(c.text)}</span> <span class="mut">· ${esc(c.kind)} · ${esc(c.status)}${c.required ? "" : " · optional"}</span>
      ${c.evidence ? `<small dir="ltr">${esc(c.evidence)}</small>` : ""}${c.note ? `<small>${esc(c.note)}</small>` : ""}</div>
      ${!["done", "cancelled", "skipped", "blocked", "paused"].includes(t.status) && (c.status === "pending" || c.status === "failed") ? `${c.kind !== "auto" ? `<button class="btn sm pri" data-pass="${esc(c.id)}">Done</button>` : ""}<button class="btn sm" data-waive="${esc(c.id)}">Waive</button>` : ""}</div>`;
  function node(t, kids, only) {
    const children = kids.get(t.id) || [], isOpen = only || open.has(t.id);
    const live = !["done", "cancelled", "skipped"].includes(t.status);
    return `<div class="tk" data-task="${esc(t.id)}"><div class="tkh"><button class="ibtn" data-toggle title="Details">${icon(isOpen ? "down" : "right", 14)}</button>
        <div class="grow"><b data-toggle dir="auto">${esc(t.title)}</b> <span class="tkst ${esc(t.status)}">${esc(t.status.replace("_", " "))}</span> <small class="mut">${t.leaf ? esc(t.assignee) : `${children.length} steps`}</small></div>
        <div class="tkbar" title="${t.progress}%"><i style="width:${t.progress}%"></i></div><small>${t.progress}%</small>
        ${t.approval && t.status === "waiting_approval" ? '<button class="btn sm pri" data-ok>Approve</button><button class="btn sm" data-no>Reject</button>' : ""}
        ${!t.parent && live && t.status !== "paused" && t.kind !== "film" ? '<button class="btn sm" data-ctl="pause">Pause</button>' : ""}${t.status === "paused" ? '<button class="btn sm" data-ctl="resume">Resume</button>' : ""}
        ${t.status === "failed" || t.status === "cancelled" ? (String(t.kind).startsWith("film") ? "" : '<button class="btn sm" data-ctl="retry">Retry</button>') : ""}${!t.parent && live ? '<button class="btn sm ghost" data-ctl="cancel">Cancel</button>' : ""}</div>
      ${t.error && t.status !== "done" ? `<div class="terr" dir="auto">${esc(t.error)}</div>` : ""}
      ${isOpen ? `${t.checks.map((c) => checkHtml(t, c)).join("")}${t.leaf ? `<button class="btn sm ghost" data-hist>History</button><div data-histbox></div>` : ""}${only ? "" : children.map((c) => node(c, kids, false)).join("")}` : ""}</div>`;
  }

  async function draw(force) {
    const all = await api.taskList(); if (!alive) return;
    $$("#tktab button", el).forEach((b) => b.classList.toggle("on", b.dataset.tab === tab));
    const key = JSON.stringify([tab, [...open], all.map((t) => [t.id, t.status, t.progress, t.error, t.checks.map((c) => c.status)])]);
    if (!force && key === last) return; last = key;
    const kids = new Map(); for (const t of all) if (t.parent) kids.set(t.parent, [...(kids.get(t.parent) || []), t]);
    const shown = tab === "inbox" ? all.filter(mine) : all.filter((t) => !t.parent).reverse();
    const box = $("#tklist", el);
    box.innerHTML = shown.length ? shown.map((t) => node(t, kids, tab === "inbox")).join("") : `<div class="empty">${icon("check", 28)}${tab === "inbox" ? "Nothing is waiting for you." : "No tasks yet."}</div>`;
    const run = async (f) => { try { await f(); } catch (e) { toast(String(e), "err"); } await draw(true); };
    const idOf = (b) => b.closest("[data-task]").dataset.task;
    $$("[data-toggle]", box).forEach((b) => (b.onclick = () => { const id = idOf(b); open.has(id) ? open.delete(id) : open.add(id); sessionStorage.setItem("taskOpen", JSON.stringify([...open])); draw(true); }));
    $$("[data-pass]", box).forEach((b) => (b.onclick = () => run(() => api.taskCheck(b.dataset.pass, true, false, ""))));
    $$("[data-waive]", box).forEach((b) => (b.onclick = async () => { const why = await promptDialog("Why is this check waived?", "", "Waive"); if (why) run(() => api.taskCheck(b.dataset.waive, false, true, why)); }));
    $$("[data-ok],[data-no]", box).forEach((b) => (b.onclick = () => run(() => api.taskDecide(idOf(b), b.hasAttribute("data-ok")))));
    $$("[data-ctl]", box).forEach((b) => (b.onclick = async () => { const id = idOf(b), a = b.dataset.ctl; if (a === "cancel" && !(await confirmDialog("Cancel this task?", "Finished steps are kept.", "Cancel task"))) return; run(() => api.taskControl(id, a)); }));
    $$("[data-hist]", box).forEach((b) => (b.onclick = async () => { const h = await api.taskHistory(idOf(b)); b.nextElementSibling.innerHTML = h.map((e) => `<div class="tkck"><small dir="ltr">${new Date(e.ts * 1000).toLocaleString()} · ${esc(e.actor)} · ${esc(e.what)}</small></div>`).join(""); }));
  }
  const loop = async () => { await draw(false).catch(() => {}); if (alive) timer = setTimeout(loop, 2500); };
  $$("#tktab button", el).forEach((b) => (b.onclick = () => { tab = b.dataset.tab; sessionStorage.setItem("taskTab", tab); draw(true); }));
  $("#tkadd", el).onclick = async () => {
    const title = $("#tktitle", el).value.trim(); if (!title) return toast("Write a title first");
    try { await api.taskCreate(title, $("#tksteps", el).value.split("\n")); $("#tktitle", el).value = ""; $("#tksteps", el).value = ""; await draw(true); } catch (e) { toast(String(e), "err"); }
  };
  await loop();
}
