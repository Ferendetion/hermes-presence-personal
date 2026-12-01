# hermes-presence-personal

An independent, privacy-first **Discord Rich Presence** companion for **Hermes Agent** on Windows 10/11, written in TypeScript and Node.js.

![Hermes Presence Preview](assets/preview.svg)

> **Not a Discord bot.** This companion runs locally on your desktop and talks directly to your running Discord Desktop client over Discord's local IPC pipe.

## Features

- **Real-time activity tracking** — Displays when Hermes is thinking, running terminal commands, reading files, writing/editing files, using browser tools, executing other tools, idle, completed, or encountering errors.
- **Three-tier Hermes integration**:
  1. **Official Hermes Plugin (`integrations/hermes-plugin/`)** — Works in **both CLI and Gateway** sessions via `ctx.register_hook()`.
  2. **Gateway Event Hook (`integrations/gateway-hook/`)** — Optional Gateway-only hook (`HOOK.yaml` + `handler.py`).
  3. **Read-Only SQLite Monitor (`src/hermes/sqlite-monitor.ts`)** — Zero-config fallback using Node's built-in `node:sqlite` (`{ readOnly: true }`), no C++ compiler required on Windows.
- **Model & profile detection** — Shows active provider, model name, and Hermes profile (`default` or `profiles/<name>`) when reliably detected.
- **Tool classification** — Maps Hermes tools (`terminal`, `read_file`, `write_file`, `patch`, `browser_exec`, `mcp__*`, etc.) to readable labels and emojis.
- **Multi-profile & stale session handling** — Scans `state.db` and `profiles/*/state.db`, supports `INCLUDE_PROFILES` / `EXCLUDED_PROFILES`, and filters stale sessions.
- **Privacy-first defaults** — Session titles, Git branches, token counts, and repository links are hidden by default. Includes `--stealth` / `PRIVACY_STEALTH_MODE=true`. Never sends prompts, conversation contents, tool arguments, tool outputs, or credentials to Discord.
- **Auto-reconnect & rate-limit safety** — Exponential-backoff reconnects when Discord restarts and throttles updates to respect Discord RPC limits.
- **Dry-run mode** — Test activity detection and payload formatting without connecting to Discord (`npm run dry-run`).

## Architecture

```text
<your-clone-folder>/                 # any path you like
├── assets/
│   └── preview.svg                 # Original SVG status preview
├── integrations/
│   ├── hermes-plugin/              # Opt-in Hermes plugin (CLI + Gateway)
│   │   ├── plugin.yaml
│   │   └── __init__.py
│   └── gateway-hook/               # Opt-in Gateway-only hook
│       ├── HOOK.yaml
│       └── handler.py
├── scripts/
│   ├── auto-setup.mjs              # Zero-prompt setup (runs on npm install)
│   ├── install.bat                 # Windows setup + build + dry-run check
│   ├── install-hermes-plugin.ps1   # Interactive opt-in plugin installer
│   └── install-gateway-hook.ps1    # Interactive opt-in gateway hook installer
├── src/
│   ├── config.ts                   # .env + CLI configuration & validation
│   ├── index.ts                    # Entry point & polling loop
│   ├── logger.ts                   # Structured leveled logger
│   ├── types.ts                    # Core TypeScript interfaces
│   ├── discord/
│   │   ├── presence-mapper.ts      # Formats sanitized ActivitySnapshot for Discord
│   │   └── rpc-client.ts           # @xhayper/discord-rpc wrapper + auto-reconnect
│   ├── hermes/
│   │   ├── live-feed.ts            # Reads sanitized live-state.json from hooks/plugin
│   │   ├── sqlite-monitor.ts       # Read-only multi-profile SQLite fallback
│   │   └── tool-classifier.ts      # Tool name -> activity kind, label, emoji
│   └── state/
│       └── activity-manager.ts     # Merges live feed + SQLite + privacy redaction
├── tests/                          # Vitest test suite (unit + SQLite + Python hooks)
├── .env.example
├── .gitignore
├── LICENSE
├── package.json
└── tsconfig.json
```

## Requirements

- **OS:** Windows 10 or Windows 11
- **Node.js:** v22.5.0 or newer (uses built-in `node:sqlite`, no `better-sqlite3` native build needed)
- **Discord Desktop:** Running locally on the same machine
- **Hermes Agent:** v0.21+ (or older versions via schema-resilient SQLite fallback)

## Installation

### Option 1 — One line, fully automatic (recommended)

```powershell
git clone https://github.com/Ferendetion/hermes-presence-personal
cd hermes-presence-personal
npm install
```

The clone lands in whatever directory you run it from, so no path needs editing.
Works the same on macOS/Linux (`~/.hermes` is detected there).

`npm install` runs `scripts/auto-setup.mjs` automatically. It builds the project, installs the
Hermes plugin into `%LOCALAPPDATA%\hermes\plugins\hermes-presence`, enables it with
`hermes plugins enable hermes-presence`, and starts the companion in the background.
No PowerShell script, no `y`/`y` prompts, no manual plugin enabling.

Paste-ready version for Hermes Agent: [`INSTALL_PROMPT.md`](INSTALL_PROMPT.md).

### Option 2 — Manual / custom Hermes home

```bat
scripts\install.bat
```

Installs dependencies, compiles to `dist/`, creates `.env` from `.env.example`, and runs a
single-shot `--dry-run --once` verification. Use this when Hermes lives outside
`%LOCALAPPDATA%\hermes` or you want to review each step first.

> Auto-setup is skipped automatically in CI. Disable it anywhere with
> `HERMES_PRESENCE_SKIP_AUTOSETUP=1`; re-run any time with `npm run setup`.

## Discord Developer Portal Setup (Optional)

**You can skip this.** The project ships a shared default Application ID, so presence works
right after `npm install`. Create your own application only if you want the Discord card to
show *your* app's name.

1. Open [Discord Developer Portal](https://discord.com/developers/applications) and click **New Application**.
2. Name it (e.g., `Hermes Agent`) and copy the **Application ID**.
3. *(Optional)* Open **Rich Presence → Art Assets** and upload custom artwork keys matching `RPC_LARGE_IMAGE_KEY` (default `hermes-mark`) and `RPC_SMALL_IMAGE_KEY` (default `hermes-active`).
4. *(Optional)* Paste your Application ID into `.env`:

   ```env
   DISCORD_CLIENT_ID=123456789012345678
   ```

   **Skip this entirely if you just want it to work.** The project ships a shared default
   Application ID (`1577330281378095155`), so an empty `DISCORD_CLIENT_ID` connects right away.
   The ID is only a public display identifier — it is not a secret and it has no per-user limit.
   Set your own app ID when you want the Discord card to show *your* application name.

## Hermes Integration Setup (Opt-In)

Out of the box, the companion works in **read-only SQLite fallback mode** without modifying your Hermes configuration.

For instant real-time updates (thinking, exact tool calls, errors):

### Option A: Official Hermes Plugin (Recommended — CLI + Gateway)

Review `integrations/hermes-plugin/__init__.py`, then run:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-hermes-plugin.ps1
```

The installer explains what hooks are registered and asks for explicit confirmation (`y/N`) before copying files to `%LOCALAPPDATA%\hermes\plugins\hermes-presence`.

### Option B: Gateway Event Hook (Gateway Sessions Only)

> **Security & Scope Notice:** Hermes Gateway Hooks execute inside the Hermes Gateway process **without a separate sandbox**, and **only fire during Gateway sessions** (Telegram, Discord, Slack, etc. — not CLI).

Review `integrations/gateway-hook/handler.py`, then run:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-gateway-hook.ps1
```

## Configuration

Edit `.env` (see `.env.example` for all options):

| Variable | Description | Default |
|---|---|---|
| `DISCORD_CLIENT_ID` | Discord Application ID | Shared default `1577330281378095155` (override optional) |
| `HERMES_HOME` | Hermes data directory | `%LOCALAPPDATA%\hermes` |
| `POLL_INTERVAL_MS` | Poll interval in ms | `2000` |
| `RPC_MIN_UPDATE_INTERVAL_MS` | Minimum ms between Discord updates | `15000` |
| `STALE_SESSION_SECONDS` | Ignore SQLite sessions older than N seconds | `1800` |
| `LIVE_FEED_TTL_SECONDS` | Live hook JSON expiration in seconds | `45` |
| `LOG_LEVEL` | `debug`, `info`, `warn`, `error` | `info` |
| `INCLUDE_PROFILES` | Comma-separated profile allowlist | *(all)* |
| `EXCLUDED_PROFILES` | Comma-separated profile blocklist | `routing-agent,hermes-admin` |
| `PRIVACY_STEALTH_MODE` | Hide model, tool, profile, branch, tokens, repo | `false` |
| `PRIVACY_HIDE_SESSION_TITLE` | Hide session titles | `true` |
| `PRIVACY_HIDE_MODEL` | Hide AI model & provider | `false` |
| `PRIVACY_HIDE_TOOL` | Hide active tool label | `false` |
| `PRIVACY_HIDE_GIT_BRANCH` | Hide Git branch name | `true` |
| `PRIVACY_HIDE_TOKENS` | Hide token counter | `true` |
| `PRIVACY_HIDE_REPO` | Hide repository button | `true` |

## Usage

```powershell
# Start with Discord RPC
npm start

# Dry-run without Discord connection
npm run dry-run

# CLI overrides
node dist/index.js --client-id 123456789012345678 --profile default --stealth --verbose
```

## Privacy & Security

- **Zero external telemetry:** Only communicates with your local Discord Desktop IPC pipe.
- **No sensitive content:** Never reads or publishes conversation messages, prompts, tool arguments, tool outputs, file paths, or API keys.
- **Read-only SQLite:** Opens `state.db` with `{ readOnly: true }`; never writes to or locks Hermes databases.
- **Opt-in hooks:** Nothing is installed into your Hermes directory without your explicit confirmation.

## Troubleshooting

- **`DISCORD_CLIENT_ID` invalid**: leave it empty to use the shared default Application ID, or set a real 17–21 digit ID.
- **Discord not connecting**: Ensure Discord Desktop (not browser-only) is running under the same Windows user session.
- **Always showing Idle**: Start an active Hermes session, or install the Hermes plugin for instant CLI/Gateway updates.

## Known Limitations

- Discord Desktop must be running locally; Discord Web is not supported by local RPC IPC.
- Discord enforces a ~15-second rate limit on Rich Presence updates, so rapid sub-second tool bursts may be coalesced.
- Gateway Hooks only fire for Gateway sessions; use the Hermes Plugin for CLI + Gateway coverage.

## Development

```powershell
npm test        # Run Vitest suite
npm run build   # Compile TypeScript
npm run dev     # Run directly with tsx
```

## License

MIT — see [LICENSE](LICENSE).
