// Live check of outside MCP servers in the real app, against the test server over HTTP on this PC. Removes what it adds and
// restores the autonomy mode. Before running, replace __FILES__ with {"url": the mock server's address}.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { if (f()) return true; await sleep(250); } return false; };
const before = (await inv("ai_status")).policy;
const call = (name, args) => inv("ai_call", { name, args, approvalId: null });
try {
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="mcp"]')); q('[data-sec="mcp"]').click(); await until(() => q("#madd"));
  q("#mname").value = "anyrec-test"; q("#murl").value = "http://example.com/mcp"; q("#madd").click(); await sleep(1200);
  ok("an insecure address is refused", !(await inv("mcp_list")).some((s) => s.name === "anyrec-test"));
  q("#mname").value = "anyrec-test"; q("#murl").value = F.url; q("#madd").click(); await until(() => qa('[data-srv="anyrec-test"] [data-tool]').length === 4);
  const tool = (n) => q(`[data-srv="anyrec-test"] [data-tool="${n}"]`);
  ok("tools are listed and all off", qa('[data-srv="anyrec-test"] [data-tool]').length === 4 && !q('[data-srv="anyrec-test"] .mcpt.ready'));
  ok("nothing is usable before allowing", !(await inv("ai_tools")).some((t) => t.name.startsWith("mcp.")));
  await inv("ai_set_policy", { policy: { ...before, mode: "approval" } });
  tool("echo").querySelector("[data-al]").click(); await until(() => tool("echo")?.classList.contains("ready"));
  ok("an allowed tool joins the app's tools", (await inv("ai_tools")).some((t) => t.name === "mcp.anyrec-test.echo" && String(t.sideEffect).toLowerCase() === "destructive"));
  const r = await call("mcp.anyrec-test.echo", { text: "hi" });
  ok("it asks for approval first", r.status === "needs_approval", r.status);
  await inv("ai_approve", { id: r.approvalId, ok: true });
  const done = await inv("ai_call", { name: "mcp.anyrec-test.echo", args: { text: "hi" }, approvalId: r.approvalId });
  ok("after approval the outside tool answers, marked untrusted", done.status === "ok" && /echo: hi/.test(JSON.stringify(done.result)) && /untrusted/.test(JSON.stringify(done.result)), JSON.stringify(done).slice(0, 160));
  let e = null; try { await inv("mcp_allow", { server: "anyrec-test", tool: "bad name!", allowed: true, sideEffect: "read" }); } catch (x) { e = String(x); }
  ok("an unusable tool name cannot be allowed", /cannot be used/.test(e || ""), e);
  q('[data-srv="anyrec-test"] [data-sw]').click(); await sleep(1500);
  ok("switching the server off removes its tools", !(await inv("ai_tools")).some((t) => t.name.startsWith("mcp.anyrec-test.")));
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
} finally { try { await inv("mcp_remove", { name: "anyrec-test" }); } catch { /* not added */ } await inv("ai_set_policy", { policy: before }); }
ok("the test server is removed", !(await inv("mcp_list")).some((s) => s.name === "anyrec-test"));
return log;
