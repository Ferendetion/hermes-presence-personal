# Security

## What this project can touch on your machine

| Surface | Access |
|---|---|
| Hermes plugin (`integrations/hermes-plugin/`) | Runs inside the Hermes process, registers read-only observer hooks, writes one JSON file |
| Gateway hook (`integrations/gateway-hook/`) | Runs inside the Hermes Gateway process **without a sandbox**, Gateway sessions only |
| SQLite monitor | Opens `state.db` with `{ readOnly: true }`; never writes, never takes locks |
| Discord | Local IPC pipe only (`\\.\pipe\discord-ipc-*`) |

Both hook integrations are **opt-in**. Review `handler.py` / `__init__.py` before installing — the
plugin register call is the whole permission surface, and every hook it subscribes to is listed in
[`docs/integrations.md`](docs/integrations.md).

## What is never collected

Prompts, responses, conversation history, tool arguments, tool outputs, file paths, environment
variables, API keys. Only a status line, model name, reasoning effort and timestamps reach Discord.

## Reporting a vulnerability

Open a private security advisory on GitHub (`Security → Report a vulnerability`) or contact the
maintainer through the repository. Please do not file public issues for security reports.

## Supported versions

The latest release on `main` receives fixes. Older commits are unsupported.