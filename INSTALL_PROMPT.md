# One-paste install

Copy everything inside the block below and paste it as a single message to Hermes Agent
(or any coding agent with shell access). No extra questions, no PowerShell prompts.

```text
Clone https://github.com/Ferendetion/hermes-presence-personal into any folder you prefer (ask me if unsure), run `npm install` inside it, then show me the output of `hermes plugins list --plain --no-bundled` filtered for hermes-presence.
```

That is the whole flow. `npm install` runs `scripts/auto-setup.mjs`, which:

1. builds the TypeScript sources (`dist/`),
2. copies the Hermes plugin into `%LOCALAPPDATA%\hermes\plugins\hermes-presence`,
3. enables it with `hermes plugins enable hermes-presence`,
4. starts the companion in the background (single instance, no window).

## Verify it worked (optional)

```powershell
hermes plugins list --plain --no-bundled
node dist/index.js --dry-run --once   # run inside the cloned folder
```

Expected: `hermes-presence` shows `enabled`, and the dry-run prints a presence payload.
Discord Desktop must be running; the card appears within ~15 seconds.

## If auto-setup is skipped

```powershell
npm run setup
```

Or opt out entirely (for example on a build machine) with `HERMES_PRESENCE_SKIP_AUTOSETUP=1`.

## Note on repository access

The repository is private, so `git clone` only works for accounts that have been granted
access. Anyone else should be given the repo (or a fork) before using this prompt.