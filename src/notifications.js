// The notification bell: unread count in the menu and a panel with the latest entries.
import { api } from "./api.js";
import { esc, icon, toast } from "./ui.js";

let timer = null, badge = null;
async function refresh() {
  try { const d = await api.notifyList(); if (badge?.isConnected) { badge.hidden = !d.unread; badge.textContent = d.unread > 99 ? "99+" : String(d.unread); } return d; }
  catch { return null; }
}
function go(link) {
  const [route, section] = link.split(":");
  if (section) sessionStorage.setItem("setsec", section);
  if (location.hash === route) dispatchEvent(new HashChangeEvent("hashchange")); else location.hash = route;
}
async function panel(anchor) {
  const old = document.querySelector(".npanel"); if (old) return old.remove();
  const d = await refresh(); if (!d) return toast("Notifications are not available", "err");
  const m = document.createElement("div"); m.className = "pmenu npanel";
  m.innerHTML = `<div class="pm-h">Notifications</div><div class="nlist">${d.items.length ? d.items.map((n) => `<button class="nitem ${n.read ? "" : "new"} ${esc(n.priority)}" data-n="${n.id}" data-link="${esc(n.link)}"><span dir="auto">${esc(n.text)}</span><small>${new Date(n.ts * 1000).toLocaleString()}</small></button>`).join("") : '<div class="mut nnone">Nothing yet.</div>'}</div>
    <div class="row gap" style="padding:8px"><button class="btn sm" data-all>Mark all read</button><span class="sp"></span><button class="btn sm" data-set>${icon("settings", 13)} Settings</button></div>`;
  document.body.append(m);
  const r = anchor.getBoundingClientRect(); m.style.bottom = `${Math.max(8, innerHeight - r.bottom)}px`;
  m.style[document.documentElement.dir === "rtl" ? "right" : "left"] = `${(document.documentElement.dir === "rtl" ? innerWidth - r.left : r.right) + 8}px`;
  const close = (e) => { if (!m.contains(e.target) && !anchor.contains(e.target)) { m.remove(); removeEventListener("pointerdown", close, true); } };
  setTimeout(() => addEventListener("pointerdown", close, true), 0);
  m.querySelectorAll("[data-n]").forEach((b) => (b.onclick = async () => { await api.notifyRead(+b.dataset.n); m.remove(); refresh(); go(b.dataset.link); }));
  m.querySelector("[data-all]").onclick = async () => { await api.notifyRead(null); m.remove(); refresh(); };
  m.querySelector("[data-set]").onclick = () => { m.remove(); go("#/settings:notify"); };
}
export function bindBell(button, count) {
  badge = count; button.onclick = () => panel(button);
  clearInterval(timer); timer = setInterval(refresh, 7000); refresh();
}
