// Live check of the MCP configuration editor, resources, prompts and log, against the test server over HTTP on this PC.
// Only web-address servers are used, so no Windows dialog appears. Does nothing if the user has MCP servers configured with
// the test name; removes what it adds (and its stored header value). Replace __FILES__ with {"url": the mock server's address}.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const inv = window.__TAURI__.core.invoke;
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const log = []; const ok = (n, v, x = "") => log.push((v ? "PASS " : "FAIL ") + n + (x ? " :: " + x : ""));
const F = __FILES__;
const until = async (f, n = 60) => { for (let i = 0; i < n; i++) { const v = await f(); if (v) return v; await sleep(300); } return null; };
const NAME = "anyrec-test";
if ((await inv("mcp_list")).some((s) => s.name === NAME)) return ["SKIP a server with the test name already exists"];
const doc = async () => JSON.parse(await inv("mcp_config"));
try {
  location.hash = "#/record"; await sleep(300); location.hash = "#/settings"; await until(() => q('[data-sec="mcp"]')); q('[data-sec="mcp"]').click(); await until(() => q("#mcjson"));
  q("#mcfg").open = true; await until(() => q("#mcjson").value);
  const d = JSON.parse(q("#mcjson").value);
  d.mcpServers[NAME] = { url: F.url, headers: { "X-Demo": "demo-value-123" } };
  q("#mcjson").value = JSON.stringify(d, null, 2); q("#mcsave").click();
  await until(async () => (await doc()).mcpServers[NAME]);
  const saved = (await doc()).mcpServers[NAME];
  ok("saving the document adds the server", saved?.url === F.url);
  ok("the header value is not shown again", saved?.headers["X-Demo"] === "${secret}" && !(await inv("mcp_config")).includes("demo-value-123"));
  let e = null; const moved = await doc(); moved.mcpServers[NAME].url = F.url + "x";
  try { await inv("mcp_config_apply", { text: JSON.stringify(moved), removeMissing: false }); } catch (x) { e = String(x); }
  ok("a stored value does not follow a new address", /enter the value again/.test(e || ""), e);
  e = null; try { await inv("mcp_config_apply", { text: '{"mcpServers":{"x":{"url":"http://example.com"}}}', removeMissing: false }); } catch (x) { e = String(x); }
  ok("an insecure address is refused", !!e, e);
  await inv("mcp_refresh", { name: NAME });
  await inv("mcp_allow", { server: NAME, tool: "env", allowed: true, sideEffect: "read" });
  const r = await inv("ai_call", { name: `mcp.${NAME}.env`, args: {}, approvalId: null });
  ok("the stored header is sent", r.status === "ok" && /configured/.test(JSON.stringify(r.result)), JSON.stringify(r).slice(0, 150));
  q('[data-sec="mcp"]').click(); await until(() => q(`[data-srv="${NAME}"] [data-browse]`));
  q(`[data-srv="${NAME}"] [data-browse]`).click(); await until(() => q(".mcpx [data-res]"));
  ok("resources and prompts are listed", !!q(".mcpx [data-res]") && !!q(".mcpx [data-prompt]"));
  q(".mcpx [data-res]").click(); await until(() => q(".mcpx [data-use]"));
  ok("a resource is shown", /resource text/.test(q(".mcout").innerText));
  q(".mcpx [data-arg]").value = "Sam"; q(".mcpx [data-prompt]").click(); await until(() => /Say hello to Sam/.test(q(".mcout")?.innerText || ""));
  ok("a prompt is filled in with its argument", /Say hello to Sam/.test(q(".mcout").innerText));
  q(`[data-srv="${NAME}"] [data-logs]`).click(); await until(() => /connected/.test(q(".mcpx").innerText));
  ok("the log shows what happened, without the stored value", /connected/.test(q(".mcpx").innerText) && !/demo-value-123/.test(q(".mcpx").innerText));
  ok("no horizontal overflow", document.documentElement.scrollWidth <= innerWidth);
  q(`[data-srv="${NAME}"] [data-browse]`).click(); await until(() => q(".mcpx [data-res]")); q(".mcpx [data-res]").click(); await until(() => q(".mcpx [data-use]"));
  q(".mcpx [data-use]").click(); await until(() => q("#agInput")?.value);
  ok("Use in chat drafts the text, marked as outside data", /outside data/.test(q("#agInput").value) && /resource text/.test(q("#agInput").value));
  q("#agInput").value = "";
} finally { try { await inv("mcp_remove", { name: NAME }); } catch { /* not added */ } }
ok("the test server is removed", !(await inv("mcp_list")).some((s) => s.name === NAME));
return log;
