# AI Studio

[Documentation](../README.md) · Next: [Models, tools, rules and agents](06-models-tools-rules.md)

An agent that plans videos, uses AnyRec's tools and works with files in a folder you choose.

> **Status:** tested with scripted events and a local stand-in server. It has not been run against a real model provider yet.

![AI Studio](../images/ai-studio.png)

## Start
1. Connect a model in **Settings → AI models** (see [the next page](06-models-tools-rules.md)).
2. Open **AI Studio**, pick a permission mode, an agent, a model and an effort level.
3. Describe what you want. <kbd>Enter</kbd> sends, <kbd>Shift</kbd>+<kbd>Enter</kbd> adds a line, <kbd>Esc</kbd> stops.

## Permission modes
| Mode | What the agent may do |
|---|---|
| Read only | Looks and recommends; never acts |
| Ask first | Prepares actions and asks before each one |
| Supervised | Runs the categories you approved and asks for the rest |
| Autonomous | Runs authorised workflows within your limits |

```mermaid
sequenceDiagram
  participant You
  participant Agent
  participant Gate as Permissions and audit
  participant Tool
  You->>Agent: Request
  Agent->>Gate: Tool call
  Gate->>You: Approval (when the mode requires it)
  You->>Gate: Allow or refuse
  Gate->>Tool: Run
  Tool-->>Agent: Result
  Agent-->>You: Answer
```

## Workspace and editor
Choose a folder, then switch to the **Files** tab. The agent can list, search and read files there. Changes and commands it suggests are **proposals**: nothing happens until you apply them, and applied changes can be undone. Commands run in PowerShell with your rights and are not sandboxed, so read them first.

![Workspace editor](../images/ai-studio-editor.png)

- Mention a file with `@path` to include it.
- Editor keys: <kbd>Ctrl</kbd>+<kbd>S</kbd> save, <kbd>Ctrl</kbd>+<kbd>F</kbd> find, <kbd>Ctrl</kbd>+<kbd>H</kbd> replace, <kbd>Ctrl</kbd>+<kbd>G</kbd> go to line, <kbd>Ctrl</kbd>+<kbd>/</kbd> comment, <kbd>Ctrl</kbd>+<kbd>W</kbd> close tab.
- You can retry or edit your last message.

It is not a full IDE: there is no completion, error checking, terminal or git integration. Images and audio are not sent to models.
