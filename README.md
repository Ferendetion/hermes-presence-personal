<div align="center">

<img src="assets/banner.svg" alt="hermes-presence-personal" width="100%">

**Show your Hermes Agent's live activity on Discord — which tool it's running, which model it's using, how long it's been working.**

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4?logo=windows&logoColor=white)](#requirements)
[![Node](https://img.shields.io/badge/node-%E2%89%A522.5-339933?logo=node.js&logoColor=white)](#requirements)
[![TypeScript](https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white)](#development)
[![Tests](https://img.shields.io/badge/tests-39%20passing-23a55a)](#development)
[![Privacy](https://img.shields.io/badge/privacy-first-8b5cf6)](#privacy)
[![License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

<img src="assets/preview.svg" alt="Discord presence preview" width="88%">

</div>

---

## ✨ What you get

| | |
|---|---|
| 💻 **Live activity** | Terminal, reading, editing, browser, subagents, thinking, errors — not just "online". |
| 🤖 **Model-aware icon** | The small Discord image follows the active AI model (OpenAI, Claude, Gemini, DeepSeek, Grok, Qwen, Mistral, Ollama, Kimi, GLM). |
| 🔁 **Survives switches** | New session or new model → same continuous timer, no flicker. |
| 🕘 **Idle that still tells a story** | Idle shows `Last: 💻 Running terminal command` and keeps the model icon. |
| 🔌 **Three data sources** | Hermes plugin (CLI + Gateway), Gateway hook, and a read-only SQLite fallback. |
| 🔒 **Privacy-first** | No prompts, no responses, no tool arguments, no paths leave your machine. |

---

## 🚀 Install

### ⭐ Recommended — let your agent do everything

**Paste on your Agent (Hermes, or any agent with shell access).** It clones, installs, connects, and verifies — you touch nothing.

```text
Install my Discord presence companion end to end:
1. git clone https://github.com/Ferendetion/hermes-presence-personal into a folder of your choice and cd into it.
2. Run `npm install` — it builds the project, installs + enables the Hermes plugin (hermes-presence) and starts the companion in the background on its own.
3. If the auto-start did not happen, run `npm run setup`.
4. Verify: `hermes plugins list --plain --no-bundled` must list hermes-presence as enabled, and `node dist/index.js --dry-run --once` must print a presence payload.
5. Make sure Discord Desktop is running, then report the folder you used, the plugin status, and the dry-run output. Do not ask me questions unless something fails.
```

### Or run it yourself

```powershell
git clone https://github.com/Ferendetion/hermes-presence-personal
cd hermes-presence-personal
npm install
```

`npm install` builds the project, installs + enables the Hermes plugin and starts the companion
in the background — no PowerShell prompts, no answers to type.

<details>
<summary><b>Manual install / custom Hermes location</b></summary>

```bat
scripts\install.bat
```

Or step by step:

```powershell
npm install --ignore-scripts
npm run build
powershell -ExecutionPolicy Bypass -File scripts\install-hermes-plugin.ps1
npm start
```

Disable auto-setup with `HERMES_PRESENCE_SKIP_AUTOSETUP=1`; re-run it any time with `npm run setup`.
</details>

---

## 🎮 Usage

| Command | What it does |
|---|---|
| `npm start` | Connect to Discord and keep presence updated |
| `npm run dry-run` | Print payloads, no Discord connection |
| `node dist/index.js --stealth` | Start with every private field hidden |

<details>
<summary><b>Requirements</b></summary>

- Windows 10/11 (macOS/Linux work too — `~/.hermes` is detected)
- Node.js **22.5+** (ships `node:sqlite`, so no native build tools needed)
- Discord **Desktop** running on the same machine
- Hermes Agent v0.21+ (older versions fall back to SQLite)
</details>

---

## ⚙️ Configuration

Everything lives in `.env` (copy `.env.example`). Sensible defaults — most people change nothing.

| Key | Default |
|---|---|
| `DISCORD_CLIENT_ID` | shared default, override only if you want your own app name |
| `POLL_INTERVAL_MS` | `2000` |
| `RPC_MIN_UPDATE_INTERVAL_MS` | `15000` |
| `PRIVACY_HIDE_SESSION_TITLE` | `true` |
| `PRIVACY_STEALTH_MODE` | `false` |

📖 Full reference: [`docs/configuration.md`](docs/configuration.md)

---

## 🧠 How it works

```text
Hermes hooks ──▶ presence/live-state.json ─┐
state.db (read-only) ──────────────────────┼─▶ ActivityManager ─▶ mapper ─▶ Discord IPC
anchor / last-activity ────────────────────┘
```

Three integration paths, the healthiest one wins. Details: [`docs/integrations.md`](docs/integrations.md)

---

## 🔒 Privacy

- **Local only** — no server, no telemetry, no analytics.
- **Never sent** — prompts, responses, conversation contents, tool arguments/outputs, file paths, API keys.
- **Read-only** — SQLite opened with `{ readOnly: true }`; Hermes config is never modified without consent.
- Turn anything off: `PRIVACY_*` flags, or one-shot `--stealth`.

---

## 🧩 Project layout

```text
src/                 config · logging · activity state · Discord RPC
integrations/        hermes-plugin (CLI+Gateway) · gateway-hook
scripts/             auto-setup · windows installers
tests/               39 tests (unit, SQLite, Python hooks)
docs/                configuration · integrations · troubleshooting
```

---

## 🛠 Development

```powershell
npm test        # vitest
npm run build   # tsc
npm run dev     # tsx watch-style run
```

---

## 🩺 Something broken?

[`docs/troubleshooting.md`](docs/troubleshooting.md) covers the usual suspects: Discord not
detected, stuck on idle, image not showing, timer reset.

---

<div align="center">

Made for [Hermes Agent](https://hermes-agent.nousresearch.com/) · MIT licensed

</div>