// What each GIF shows. Every scenario starts from the home screen of a throwaway copy with demo data.
export function scenarios(cfg) {
  const sec = async (p, k) => { await p.hover(`[data-sec="${k}"]`, 200); await p.run(`q('[data-sec="${k}"]').click();`); await p.wait(1400); };
  const settings = async (p, k) => { await p.go("#/settings", 1500); await sec(p, k); };
  const ws = JSON.stringify(cfg.workspace);
  return [
    { name: "01-tour", run: async (p) => {
      await p.caption("The main areas of AnyRec");
      for (const [go, text] of [["library", "Library: recordings and screenshots"], ["studio", "Studio: multi-track editing"], ["agent", "AI Studio: an agent that asks before acting"], ["tasks", "Tasks: planned work with checklists"], ["settings", "Settings: profiles, devices, AI and automation"], ["record", "Home: start from a preset"]]) { await p.click(`[data-go="${go}"]`, 500); await p.caption(text); await p.wait(1500); }
    } },
    // the recorder dock is not filmed: its Window mode shows the titles of windows open on the PC
    { name: "03-library", run: async (p) => {
      await p.click('[data-go="library"]', 2500); await p.caption("Filter by type");
      await p.click("button|Videos"); await p.click("button|Screenshots"); await p.click("button|All");
      await p.caption("Search"); await p.type('input[placeholder^="Search recordings"]', "onboard", 1500);
    } },
    { name: "04-video-editor", setup: (m) => m.go(`#/edit/${encodeURIComponent("Product walkthrough.mp4")}`, 3500), run: async (p) => {
      await p.caption("Play, split and remove what you do not need"); await p.key(" ", "Space", 32, 0, 2500); await p.key(" ", "Space", 32, 0, 500);
      await p.click("button|Split", 1200); await p.caption("Change the speed"); await p.click("button|1.5×", 1000); await p.click("button|1×", 600);
      await p.caption("Export as MP4, GIF or MP3"); await p.click("#exp", 2000); await p.click("body", 300);
    } },
    { name: "05-annotate-screenshot", setup: (m) => m.go(`#/edit/${encodeURIComponent("Dashboard screenshot.png")}`, 2500), run: async (p) => {
      const r = await p.rect("canvas"), at = (x, y) => ({ x: r.x + r.w * x, y: r.y + r.h * y });
      await p.caption("Arrows"); await p.click('[data-tool="arrow"]', 400); await p.drag(at(0.12, 0.2), at(0.32, 0.4));
      await p.caption("Rectangles"); await p.click('[data-tool="rect"]', 400); await p.drag(at(0.25, 0.38), at(0.75, 0.62));
      await p.caption("Freehand"); await p.click('[data-tool="pen"]', 400); await p.drag(at(0.3, 0.75), at(0.7, 0.8));
      await p.caption("Undo"); await p.click("button|Undo", 1200);
    } },
    { name: "06-studio", run: async (p) => {
      await p.go(`#/edit/${encodeURIComponent("Product walkthrough.mp4")}`, 3000); await p.caption("Send a recording to Studio"); await p.click("button|Edit in Studio", 5000);
      await p.caption("Text, elements, captions, animation and looks"); for (const t of ["Text", "Elements", "Captions", "Animate", "Looks", "Media"]) await p.click(`button|${t}`, 1100);
      await p.caption("Add another clip to the timeline"); await p.click("[data-addl]", 2000);
      await p.caption("Preview"); await p.key(" ", "Space", 32, 0, 3000); await p.key(" ", "Space", 32, 0, 600);
    } },
    { name: "07-workspace-editor", setup: (m) => m.run(`await inv("workspace_open",{path:${ws}});`), run: async (p) => {
      await p.go("#/agent", 2000); await p.caption("A folder you choose, with an editor"); await p.click('[data-tab="files"]', 900); await p.click('[data-dir="src"]', 900); await p.click('[data-file="src/timer.js"]', 1500);
      await p.click('[data-file="README.md"]', 1200); await p.caption("Tabs, find and replace"); await p.click(".age-tab [data-go]", 900); await p.click("#ageText", 300); await p.key("f", "KeyF", 70, 2, 500); await p.type("#ageQ", "left", 1200);
      await p.key("Escape", "Escape", 27, 0, 600); await p.caption("Ask the agent about selected lines"); await p.run(`const a=q("#ageText");a.focus();a.setSelectionRange(0,a.value.indexOf("const"));`); await p.wait(1200); await p.click("#ageAsk", 2200);
    }, after: (m) => m.run(`await inv("workspace_open",{path:""});`) },
    { name: "08-ai-chat-stand-in", setup: (m) => m.run(`await inv("llm_save_provider",{id:"standin",name:"Stand-in",baseUrl:"http://127.0.0.1:47822/v1",tools:true});await inv("llm_set_models",{id:"standin",models:["stand-in-1"]});sessionStorage.removeItem("agentChat");`), run: async (p) => {
      await p.go("#/agent", 2000); await p.caption("Demo with a local stand-in server, not a real AI model"); await p.choose("#agModel", "standin/stand-in-1");
      await p.type("#agInput", "What is the state of my project?", 700); await p.click("#agSend", 4000);
      await p.caption("The agent called a tool, then answered"); await p.wait(2500);
    }, after: (m) => m.run(`const id=sessionStorage.getItem("agentChat");if(id)await inv("agent_delete",{id}).catch(()=>{});sessionStorage.removeItem("agentChat");await inv("llm_remove_provider",{id:"standin"});`) },
    { name: "09-ai-models", run: async (p) => {
      await settings(p, "models"); await p.caption("Hosted providers or models on this PC");
      for (const n of ["OpenAI", "Google Gemini", "OpenRouter", "Ollama (this PC)", "Anthropic"]) await p.click(`#modelsbox button|${n}`, 1100);
      await p.scroll(500, 1500);
    } },
    { name: "10-permissions", run: async (p) => {
      await settings(p, "aicore"); await p.caption("Choose how much the agent may do");
      for (const m of ["approval", "supervised", "autonomous", "assistant"]) await p.click(`[data-mode="${m}"]`, 1200);
      await p.caption("Emergency stop"); await p.click('[data-t="estop"]', 1500); await p.click('[data-t="estop"]', 1000); await p.caption("Spend caps"); await p.scroll(400, 1500);
    } },
    { name: "11-tasks", run: async (p) => {
      await p.click('[data-go="tasks"]', 1500); await p.caption("A task with steps");
      await p.type('input[placeholder="New task"]', "Publish the launch video", 400); await p.type('[placeholder^="Steps"]', "Trim the intro", 300);
      await p.click("button|Add task", 1800); await p.click("b|Publish the launch video", 2200);
    } },
    { name: "12-automations", run: async (p) => {
      await settings(p, "autos"); await p.caption("Automations start switched off");
      await p.type("#uname", "Morning review", 500); await p.type("#utitle", "Look at yesterday's recordings", 500); await p.click("#uadd", 2200);
      await p.caption("A dry run shows what would happen"); await p.click('[data-u="dry"]', 3000);
    }, after: (m) => m.run(`for(const a of (await inv("auto_list")).automations) await inv("auto_remove",{id:a.id});`) },
    { name: "13-rules", run: async (p) => {
      await settings(p, "rules"); await p.caption("Tell the agent your rules");
      await p.type("#rtext", "End every caption with #AnyRec", 700); await p.click("#radd", 2500); await p.scroll(500, 2000);
    }, after: (m) => m.run(`for(const r of (await inv("rules_list")).rules) await inv("rule_remove",{id:r.id}).catch(()=>{});`) },
    { name: "14-skills", run: async (p) => {
      await settings(p, "skills"); await p.caption("Skills load only when a task needs them"); await p.click('[data-sk="view"]', 2200); await p.scroll(500, 1500);
    } },
    { name: "15-mcp", run: async (p) => {
      await settings(p, "mcp"); await p.caption("Connect an MCP server (a local test server here)");
      await p.type("#mname", "demo", 300); await p.type("#murl", cfg.mcp, 500); await p.click("#madd|Add", 3500);
      await p.caption("Every tool starts off until you allow it"); await p.scroll(500, 2500);
    }, after: (m) => m.run(`await inv("mcp_remove",{server:"demo"}).catch(()=>{});`) },
    { name: "16-plugin-packs", run: async (p) => {
      await settings(p, "packs"); await p.caption("Review a pack before installing it"); await p.click("#packsbox button|Review", 2500); await p.scroll(500, 2500);
    } },
    { name: "17-capabilities", run: async (p) => {
      await settings(p, "caps"); await p.caption("Search everything the app can do"); await p.type("#capq", "subtitles", 2500); await p.scroll(300, 1500);
    } },
    { name: "18-recording-settings", run: async (p) => {
      await settings(p, "rec"); await p.caption("Quality, frame rate, encoder and behaviour"); await p.scroll(500, 1200); await p.scroll(500, 1200);
      await sec(p, "audio"); await p.caption("Microphone and system sound"); await p.wait(1200); await sec(p, "cam"); await p.caption("Camera card"); await p.wait(1500);
    } },
    { name: "19-command-search", run: async (p) => {
      await p.caption("Ctrl+K finds any command"); await p.key("k", "KeyK", 75, 2, 1200);
      for (const ch of "studio") { await p.call("Input.insertText", { text: ch }); await p.wait(120); } await p.wait(2000); await p.key("Escape", "Escape", 27, 0, 800);
    } },
    { name: "20-arabic", run: async (p) => {
      await settings(p, "look"); await p.caption("Switch to Arabic: the whole app turns right-to-left"); await p.click('[data-lang="ar"]', 3500);
      await p.go("#/record", 2000); await p.caption("العربية"); await p.wait(1500); await p.go("#/library", 2500);
    }, after: async (m) => { await m.run(`location.hash="#/settings";await sleep(1500);q('[data-sec="look"]').click();await sleep(600);q('[data-lang="en"]').click();`); await m.wait(2500); } },
  ];
}
