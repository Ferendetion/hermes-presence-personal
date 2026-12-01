# Configuration

All settings live in `.env` (copy from `.env.example`). Every value also has a CLI flag where noted.

## Discord

| Variable | Default | Meaning |
|---|---|---|
| `DISCORD_CLIENT_ID` | `1577330281378095155` (shared) | Discord Application ID. Leave empty to use the shared one, or set your own so the card shows your app name. |
| `RPC_APP_NAME` | `Hermes Agent` | Name shown on the card. |
| `RPC_LARGE_IMAGE_KEY` | bundled HTTPS icon | Large image: art-asset key **or** any `https://` image URL. |
| `RPC_LARGE_IMAGE_TEXT` | `Hermes Agent` | Tooltip under the large image. |
| `RPC_SMALL_IMAGE_KEY` | bundled HTTPS icon | Fallback small icon when no model icon applies. |
| `RPC_MODEL_ICONS_ENABLED` | `true` | Show an AI-model icon as the small image. |
| `RPC_MODEL_ASSET_MAP` | *(empty)* | Extra model → icon map, e.g. `gpt=custom-key,claude=https://…png`. |
| `RPC_SHOW_EFFORT` | `true` | Show Hermes reasoning effort (`agent.reasoning_effort`) in the state line. |
| `RPC_IDLE_TEXT` | `Idle — waiting for tasks` | Text shown while idle. |
| `RPC_SHOW_ELAPSED_TIME` | `true` | Show the single global timer. |
| `RPC_REPO_BUTTON_LABEL` / `RPC_REPO_URL` | `View Project` / *(empty)* | Optional button. |

## Hermes

| Variable | Default | Meaning |
|---|---|---|
| `HERMES_HOME` | `%LOCALAPPDATA%\hermes` (`~/.hermes` elsewhere) | Hermes data directory. |
| `HERMES_PRESENCE_FILE` | `<hermes>/presence/live-state.json` | Live feed written by the plugin. |
| `HERMES_REASONING_EFFORT` | *(from config.yaml)* | Override the effort label shown on Discord. |
| `INCLUDE_PROFILES` | *(all)* | Comma-separated allowlist. |
| `EXCLUDED_PROFILES` | `routing-agent,hermes-admin` | Comma-separated blocklist. |

## Timing

| Variable | Default | Meaning |
|---|---|---|
| `POLL_INTERVAL_MS` | `2000` | How often activity is sampled. |
| `RPC_MIN_UPDATE_INTERVAL_MS` | `15000` | Minimum gap between Discord updates (rate-limit safety). |
| `STALE_SESSION_SECONDS` | `1800` | Ignore SQLite sessions older than this. |
| `LIVE_FEED_TTL_SECONDS` | `45` | Treat the live feed as idle after this. |
| `LOG_LEVEL` | `info` | `debug` / `info` / `warn` / `error`. |

## Privacy

| Variable | Default | Effect |
|---|---|---|
| `PRIVACY_STEALTH_MODE` | `false` | Hides model, tool, profile, branch, tokens, repo. |
| `PRIVACY_HIDE_SESSION_TITLE` | `true` | Session titles stay private. |
| `PRIVACY_HIDE_MODEL` | `false` | Hide model/provider. |
| `PRIVACY_HIDE_TOOL` | `false` | Hide the active tool. |
| `PRIVACY_HIDE_GIT_BRANCH` | `true` | Hide Git branch. |
| `PRIVACY_HIDE_TOKENS` | `true` | Hide token counters. |
| `PRIVACY_HIDE_REPO` | `true` | Hide the repository button. |

Never published regardless of settings: prompts, responses, conversation history, tool arguments, tool outputs, file paths, credentials.

## CLI flags

```
--client-id <id>     override DISCORD_CLIENT_ID
--hermes-home <path> override HERMES_HOME
--env <path>         use a different .env file
--poll-interval <ms> override POLL_INTERVAL_MS
--profile <name>     display only one Hermes profile
--stealth            enable full stealth mode
--dry-run, -n        no Discord connection
--verbose, -v        debug logs
```