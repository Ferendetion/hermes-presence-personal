# Changelog

All notable changes to this project are documented here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) · [SemVer](https://semver.org/).

## [1.0.0] — 2026-12-01

### Added
- Discord Rich Presence for Hermes Agent: live activity, tool labels, model icon, single global timer.
- Three data sources: Hermes plugin hooks (CLI + Gateway), Gateway event hook, read-only SQLite fallback
  via `node:sqlite`.
- Per-session model detection with provider prefixes stripped (`custom:local…` → bare model name).
- Single timer that can never reset: only the earliest Hermes boot stamp is adopted, so extra
  processes/restarts can no longer start a second clock (delete `presence/anchor.json` to reset it).
- Reasoning-effort display as a short tag (`medium` → `med`, `high`, `xhigh`) read from the active session,
  falling back to `agent.reasoning_effort`; the state line is compacted so it survives mobile truncation.
- Idle keeps the AI model (name + icon) without replaying the last task.
- Multi-profile scanning with `INCLUDE_PROFILES` / `EXCLUDED_PROFILES` and stale-session filtering.
- Privacy controls (`PRIVACY_*`, `--stealth`) with safe defaults; no prompts, responses, arguments or paths.
- Auto-reconnect with exponential backoff, update throttling, single-instance lock, dry-run mode.
- Zero-prompt install: `npm install` builds, installs the plugin, enables it and starts the companion.
- Docs: configuration, integrations, troubleshooting; CI on Windows for Node 22/24.

[1.0.0]: https://github.com/Ferendetion/hermes-presence-personal/releases/tag/v1.0.0