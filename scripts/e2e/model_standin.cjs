// STAND-IN model server for the checks (this PC only, no real model): first asks for a tool, then answers.
const http = require("http");
http.createServer((q, s) => {
  let b = ""; q.on("data", (d) => (b += d)).on("end", () => {
    if (q.url === "/v1/models") { s.writeHead(200, { "content-type": "application/json" }); return s.end(JSON.stringify({ data: [{ id: "stand-in-1" }] })); }
    const r = JSON.parse(b || "{}"), answered = (r.messages || []).some((m) => m.role === "tool");
    console.log(JSON.stringify({ url: q.url, tools: (r.tools || []).length, answered }));
    const chunks = answered
      ? [{ choices: [{ delta: { content: "This is the stand-in answer." }, finish_reason: "stop" }] }]
      : [{ choices: [{ delta: { tool_calls: [{ index: 0, id: "c1", function: { name: "world__query", arguments: "{}" } }] }, finish_reason: "tool_calls" }] }];
    s.writeHead(200, { "content-type": "text/event-stream" });
    s.end(chunks.map((c) => `data: ${JSON.stringify(c)}\n\n`).join("") + "data: [DONE]\n\n");
  });
}).listen(47822, "127.0.0.1");
