# Security

## Reporting
Please report vulnerabilities privately through **Security → Report a vulnerability** on this repository. Do not open a public issue, and never include API keys.

## Model
- Recordings and settings stay on your PC. There is no AnyRec server or telemetry service.
- Keys are kept in the Windows Credential Manager.
- Hosted models receive what you send and what the agent reads.
- Agent actions pass permission modes, spend caps, an audit log and an emergency stop.
- Outside tools, rule files, packs and agent proposals start switched off.

## Known limits
- Local MCP servers and workspace commands run with your user rights; they are not sandboxed.
- Plugins you switch on have full access to AnyRec.
- Releases and plugin packs are not signed.
- Only the latest release receives fixes.
