# Models, tools, rules and agents

[Documentation](../README.md) · Next: [Automation](07-automation.md)

## Models
**Settings → AI models**

![AI models](../images/settings-models.png)

Built-in choices: Anthropic, OpenAI, Google Gemini, OpenRouter, Groq, Mistral, DeepSeek, xAI, Together, Ollama and LM Studio. You can add any other OpenAI-compatible address.

1. Select a provider.
2. Paste your API key **in the app**. Local providers need none.
3. Fetch or type model names.
4. Enter each paid model's price per million tokens, so spend caps work. Without a price, paid calls are refused.

A chat stays with the provider it started with.

## Spend caps and emergency stop
**Settings → AI control** sets the mode, caps per job, day and month, and an emergency stop that halts all actions.

![AI control](../images/settings-aicore.png)

## MCP servers
**Settings → MCP servers** connects tools from other programs, over a local program (stdio) or a web address (HTTP).

![MCP servers](../images/settings-mcp.png)

- Every new tool is **off**. Allow what you need and say what it can do.
- A tool that changes is switched off until you review it.
- You can edit all servers as JSON, browse resources and prompts, and read logs.
- A local server is an ordinary program with your rights. Add only ones you trust.
- OAuth and the older SSE transport are not supported.

AnyRec can also **be** an MCP server: the `anyrec-mcp.exe` program exposes its tools on stdin and stdout.

## Rules
**Settings → Rules & hooks**. Guidance rules are told to the agent; check and block rules are enforced by the app.

![Rules](../images/settings-rules.png)

Project rule files are read from `.anyrec/rules`, `.cursor/rules`, `AGENTS.md` and `.cursorrules` in your workspace. They stay off until you review them, and a changed file needs review again.

## Skills
Instructions the agent loads when a task calls for them. Scripts inside skills are never run.

![Skills](../images/settings-skills.png)

## Agents
A role with instructions, a model, allowed tools and hard limits.

![Agents](../images/settings-agents.png)

## Capabilities and plugin packs
**Capabilities** lists everything the app and agent can do, with switches. **Plugin packs** add skills, rules, agents and automations together; they contain no code and arrive switched off. Packs are not signed.

| Capabilities | Plugin packs |
|---|---|
| ![Capabilities](../images/settings-caps.png) | ![Packs](../images/settings-packs.png) |
