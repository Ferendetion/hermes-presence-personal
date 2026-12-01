# Contributing

Small project, small rules.

## Setup

```powershell
git clone https://github.com/Ferendetion/hermes-presence-personal
cd hermes-presence-personal
npm install --ignore-scripts   # skip auto-setup while developing
npm run build
npm test
```

Use `npm run dev` (tsx) or `node dist/index.js --dry-run --verbose` to iterate without Discord.

## Before opening a PR

1. `npm test` passes and `npm run build` is clean.
2. Behaviour changes come with a test (`tests/`), especially for state mapping and privacy rules.
3. Never commit `.env`, `state.db`, logs, or anything under `presence/`.
4. Keep modules separated by responsibility: `hermes/` reads data, `state/` merges it, `discord/` renders it.

## Adding a tool or model

- **Tool label:** add an entry to `src/discord/tool-classifier.ts` (kind, label, emoji).
- **Model icon:** add a matcher in `src/discord/model-assets.ts` (public HTTPS PNG; SVG will not render
  in Discord).
- **Model label rule:** provider prefixes are stripped in `src/discord/model-label.ts` — keep local or
  proxy providers hidden.

## Privacy rules (non-negotiable)

Never publish prompts, responses, tool arguments/outputs, file paths, tokens, or credentials.
Anything new that reaches Discord must go through `presence-mapper.ts` and respect the `PRIVACY_*` flags
and `--stealth`.

## Commit style

Conventional-ish, one line: `feat: …`, `fix: …`, `docs: …`, `test: …`, `chore: …`.