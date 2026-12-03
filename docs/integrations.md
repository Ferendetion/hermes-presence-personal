# Hermes integration

Three ways to read Hermes activity. They are additive — the first available one wins.

## 1. Hermes plugin (recommended — CLI + Gateway)

`integrations/hermes-plugin/` registers observer hooks through `ctx.register_hook()`:

| Hook | Used for |
|---|---|
| `on_session_start`, `on_session_reset`, `on_session_finalize` | session boundaries |
| `pre_api_request`, `on_stream_start` | thinking / model + provider changes |
| `pre_tool_call`, `post_tool_call` | active tool and its outcome |
| `api_request_error` | error state |
| `on_session_end`, `agent_loop_stopped` | completion / idle |

It writes only sanitized metadata (activity kind, model, provider, tool name, timestamps) to
`<hermes home>/presence/live-state.json`. It also auto-starts the companion once per boot when
`companion-path.txt` points at a built checkout.

Installed automatically by `npm install` (see `scripts/auto-setup.mjs`); to re-run it:

```powershell
npm run setup
```

## 2. Gateway hook (Gateway sessions only)

`integrations/gateway-hook/` uses `HOOK.yaml` + `handler.py` for
`gateway:startup`, `session:*`, `agent:start|step|end`.

> Security: Hermes Gateway Hooks run inside the Gateway process **with no sandbox**, and only
> fire for Gateway sessions (Telegram, Discord, Slack, …), never CLI. Review `handler.py`
> before installing.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-gateway-hook.ps1
```

## 3. Read-only SQLite (fallback, zero config)

Opens `<hermes home>/state.db` and `profiles/*/state.db` with `{ readOnly: true }` using Node's
built-in `node:sqlite` — no native build, no writes, no locks taken.

- Columns are discovered with `PRAGMA table_info`, so older/newer schemas keep working.
- Sessions older than `STALE_SESSION_SECONDS` are ignored.
- Only metadata is read: model, provider, profile, timestamps, tool counters, latest tool name.

## Data flow

```text
Hermes (CLI/Gateway) ──plugin hooks──▶ presence/live-state.json ─┐
Hermes state.db (read-only) ─────────────────────────────────────┼─▶ ActivityManager ─▶ presence mapper ─▶ Discord IPC
presence/last-activity.json, anchor.json ────────────────────────┘
```

Timer origin (`anchor.json`) and the last activity (`last-activity.json`) are persisted, so the
counter survives companion restarts and session/agent/model switches. The anchor stores the PID of
the Hermes process that owns it: the timer resets **only** when that process is gone (a real Hermes
restart). A parallel process — Gateway, a second CLI, another profile — never moves it. Delete
`anchor.json` to force a reset.