# Troubleshooting

## Nothing appears on Discord
1. Discord **Desktop** must be running (browser-only Discord has no IPC pipe).
2. Discord → Settings → Activity Privacy → *Share your detected activities* = ON.
3. Check the companion: `node dist/index.js --verbose` should print
   `Connected to Discord Desktop RPC`.

## Shows idle while Hermes is working
- The live feed is stale or the plugin is not loaded:
  `hermes plugins list --plain --no-bundled` → `hermes-presence` must be `enabled`.
- Feed file: `<hermes home>/presence/live-state.json` should update every few seconds.
- Without the plugin, the SQLite fallback only sees sessions written in the last 30 minutes.

## Timer looks wrong
- One global timer is intentional. It starts when Hermes boots and is stored in
  `presence/anchor.json`.
- Delete that file to reset it.

## `DISCORD_CLIENT_ID must be numeric`
Leave `DISCORD_CLIENT_ID` empty to use the shared default, or paste a real 17–21 digit ID.

## Two presences fighting / flickering
Only one companion may run. Check `<hermes home>/presence/companion.pid`; a stale PID file is
detected and replaced automatically.

## Images missing
Discord requires a raster image (`PNG`/`JPG`/`WebP`) reachable over HTTPS — SVG is not
supported, and local file paths are ignored. Point `RPC_LARGE_IMAGE_KEY` at an HTTPS PNG, or
upload art assets in the Developer Portal and use the asset key.

## Reset everything
```powershell
# stop the companion
node -e "const fs=require('fs');const p=require('path');const f=p.join(process.env.LOCALAPPDATA,'hermes','presence','companion.pid');try{process.kill(+fs.readFileSync(f,'utf8').trim());}catch{}"
Remove-Item "$env:LOCALAPPDATA\hermes\presence" -Recurse -Force
npm run setup
```