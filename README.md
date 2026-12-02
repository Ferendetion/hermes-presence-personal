<div align="center">

<img src="assets/banner.svg" alt="hermes-presence-personal" width="100%">

**Show your Hermes Agent's live activity on Discord — which tool it's running, which model it's using, how long it's been working.**

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4?logo=windows&logoColor=white)](#requirements)
[![Node](https://img.shields.io/badge/node-%E2%89%A522.5-339933?logo=node.js&logoColor=white)](#requirements)
[![TypeScript](https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white)](#development)
[![Tests](https://img.shields.io/badge/tests-53%20passing-23a55a)](#development)
[![License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

<img src="assets/preview.png" alt="Discord presence preview" width="70%">

</div>

---

## ✨ What you get

| | |
|---|---|
| 💻 **Live activity** | Terminal, reading, editing, browser, subagents, thinking, errors — not just "online". |
| 🤖 **Model-aware icon** | The small Discord image follows the active AI model, and the state line stays short enough to read on mobile (`model · high`). |
| 🔁 **Survives switches** | New session or new model → same continuous timer, no flicker. |
| 🕘 **Idle that still shows context** | While idle the card keeps the AI model (name + icon); the last task is not repeated. |
| 🔌 **Three data sources** | Hermes plugin (CLI + Gateway), Gateway hook, and a read-only SQLite fallback. |
| 🔒 **Nothing private goes out** | Only a status line and a timer — never prompts, responses, arguments, or file paths. |

---

## 🚀 Install

### ⭐ Recommended — paste this on your Agent

```text
Clone https://github.com/Ferendetion/hermes-presence-personal anywhere and run `npm install` in it, then tell me the folder.
```

That one line is the whole install: it builds, enables the Hermes plugin, starts the companion,
and it relaunches by itself every time Hermes starts. Discord must be open.

### Or run it yourself

```powershell
git clone https://github.com/Ferendetion/hermes-presence-personal
cd hermes-presence-personal
npm install
```

<details>
<summary><b>Manual install / custom Hermes location</b></summary>

```powershell
npm install --ignore-scripts   # skip auto-setup
npm run setup                  # build + install/enable the plugin + start the companion
```

`npm run setup` accepts `HERMES_HOME` when Hermes lives outside `%LOCALAPPDATA%\hermes`.
Disable the automatic run with `HERMES_PRESENCE_SKIP_AUTOSETUP=1`.
</details>

---

## 🎮 Usage

| Command | What it does |
|---|---|
| `npm start` | Connect to Discord and keep presence updated |
| `npm run dry-run` | Print payloads, no Discord connection |
| `node dist/index.js --stealth` | Start with every private field hidden |
| `node dist/index.js pause` | Hide the card for a while (companion keeps running) |
| `node dist/index.js resume` | Show it again |
| `node dist/index.js status` | Check whether presence is paused |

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

## 🔒 What is sent (and what is not)

- **Sent to Discord:** a status line (`Running terminal command`), the model icon, and the timer.
- **Never sent:** prompts, responses, conversation contents, tool arguments/outputs, file paths, API keys.
- **Local only:** no server, no telemetry, no analytics; SQLite is opened read-only.
- Hide anything you like: `PRIVACY_*` flags, or one-shot `--stealth`.

---

## 🧩 Project layout

```text
src/                 config · logging · activity state · Discord RPC
integrations/        hermes-plugin (CLI+Gateway) · gateway-hook
scripts/             auto-setup · windows installers
tests/               49 tests (unit, SQLite, Python hooks)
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

Contributing rules live in [`CONTRIBUTING.md`](CONTRIBUTING.md), hook permissions in
[`SECURITY.md`](SECURITY.md), release history in [`CHANGELOG.md`](CHANGELOG.md).

---

<div align="center">

Made for [Hermes Agent](https://hermes-agent.nousresearch.com/) · MIT licensed

</div>