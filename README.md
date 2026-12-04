<div align="center">

<img src="assets/banner.svg" alt="hermes-presence-personal" width="100%">

**Show your Hermes Agent's live activity on Discord — which tool it's running, which model it's using, how long it's been working.**

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4?logo=windows&logoColor=white)](#requirements)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust&logoColor=white)](#requirements)
[![Tests](https://img.shields.io/badge/tests-56%20passing-23a55a)](#development)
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
| 🔌 **Three data sources** | Hermes plugin (CLI + Gateway), Gateway hook, and a read-only SQLite fallback (`rusqlite`). |
| 🔒 **Nothing private goes out** | Only a status line and a timer — never prompts, responses, arguments, or file paths. |
| 🔄 **Follows Hermes itself** | Discord shows the activity while Hermes is running and clears it when Hermes quits; reopening Hermes brings it back with a fresh timer. |

---

## 🚀 Install

### ⭐ Recommended — paste this on your Hermes Agent

```text
Clone https://github.com/Ferendetion/hermes-presence-personal anywhere, run `cargo build --release && node scripts/auto-setup.mjs` in it, then tell me the folder.
```

That one prompt builds the Rust companion, installs and enables the Hermes plugin, starts `hermes-presence-personal.exe`, and auto-relaunches whenever Hermes starts. Discord Desktop must be open.

### Or download the prebuilt binary (Windows)

Download `hermes-presence-personal.exe` from [Releases](https://github.com/Ferendetion/hermes-presence-personal/releases) and run it with Discord Desktop open.

<details>
<summary><b>Manual / custom Hermes location</b></summary>

`node scripts/auto-setup.mjs` accepts `HERMES_HOME` when Hermes lives outside `%LOCALAPPDATA%\hermes`.
Skip auto-setup with `HERMES_PRESENCE_SKIP_AUTOSETUP=1`.
</details>

---

## 🎮 Usage

| Command | What it does |
|---|---|
| `cargo run --release` | Connect to Discord and keep presence updated |
| `cargo run -- --dry-run --verbose` | Print payloads, no Discord connection |
| `hermes-presence-personal --stealth` | Start with every private field hidden |
| `hermes-presence-personal pause` | Hide the card for a while (companion keeps running) |
| `hermes-presence-personal resume` | Show it again |
| `hermes-presence-personal status` | Check whether presence is paused |

<details>
<summary><b>Requirements</b></summary>

- Windows 10/11 (macOS/Linux work too — `~/.hermes` is detected)
- Rust toolchain (`cargo` + `rustc`, `x86_64-pc-windows-gnu` or `msvc`) when building from source
- Discord **Desktop** running on the same machine
- Hermes Agent v0.21+ (older versions fall back to SQLite)

The companion auto-detects Hermes (`Hermes.exe` / `hermes.exe`): it activates presence when Hermes starts and clears it when Hermes quits. Set `HERMES_ALWAYS_ON=1` to keep it active without Hermes (headless/hosted feeds).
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
src/                 Rust companion (config · logging · activity state · Discord IPC)
integrations/        hermes-plugin (CLI+Gateway) · gateway-hook
scripts/             auto-setup · windows installers
tests/               56 parity tests (unit, SQLite, Python hooks)
docs/                configuration · integrations · troubleshooting
```

---

## 🛠 Development

```powershell
cargo test                                  # 56 parity + Python hook tests
cargo clippy --all-targets -- -D warnings   # lint
cargo build --release                       # release binary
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