// Live check of notifications in the real app with a local webhook receiver. Does not enable Windows alerts.
// Restores the preferences and autonomy mode and rejects the approval it creates; the caller removes the test entries.
// Before running, replace __FILES__ with {"hook": local receiver address}.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(500); } return null; };
const before = (await inv("ai_status")).policy, saved = (await inv("notify_settings")).prefs;
let approval = null;
try {
  await sleep(7000); // the first pass only remembers existing history
  const start = (await inv("notify_list")).items.length;
  await inv("ai_set_policy", { policy: { ...before, mode: "approval" } });
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="notify"]')); q('[data-sec="notify"]').click(); await until(() => q("#nsave"));
  ok("seven kinds in the preferences", qa("#notifybox [data-kind]").length === 7);
  ok("windows alerts and webhook start unticked", !qa('#notifybox [data-ch="windows"]:checked, #notifybox [data-ch="webhook"]:checked').length || saved.webhook_url !== "");
  q("#nurl").value = "http://example.com/x"; q("#nsave").click(); await sleep(1200);
  ok("an insecure webhook address is refused", (await inv("notify_settings")).prefs.webhook_url === saved.webhook_url);
  q("#nurl").value = F.hook; q('[data-kind="approval.needed"] [data-ch="webhook"]').checked = true; q("#nsave").click(); await sleep(1500);
  ok("preferences are saved", (await inv("notify_settings")).prefs.webhook_url === F.hook);
  const r = await inv("ai_call", { name: "llm.complete", args: { prompt: "notification test" }, approvalId: null }); approval = r.approvalId;
  const got = await until(async () => { const l = await inv("notify_list"); return l.items.length > start || l.items.some((i) => !i.read && /approval/i.test(i.text)) ? l : null; }, 30);
  ok("an approval request appears as a notification", !!got && got.unread >= 1, got?.items[0]?.text);
  await until(() => q("#nbadge") && !q("#nbadge").hidden, 30);
  ok("the bell shows the unread count", q("#nbadge") && !q("#nbadge").hidden, q("#nbadge")?.textContent);
  const sent = await until(async () => (await inv("notify_settings")).deliveries.find((d) => d.channel === "webhook" && d.state === "sent"), 90);
  ok("the webhook delivery is sent", !!sent);
  q("#nbell").click(); await until(() => q(".npanel .nitem"), 20);
  ok("the panel lists it", !!q(".npanel .nitem.new"));
  q(".npanel [data-all]").click(); await sleep(1200);
  ok("mark all read clears the count", (await inv("notify_list")).unread === 0 && q("#nbadge").hidden);
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally {
  if (approval) { try { await inv("ai_approve", { id: approval, ok: false }); } catch { /* decided */ } }
  await inv("notify_save", { prefs: saved, secret: null }); await inv("ai_set_policy", { policy: before });
}
ok("preferences restored", (await inv("notify_settings")).prefs.webhook_url === saved.webhook_url);
return log;
