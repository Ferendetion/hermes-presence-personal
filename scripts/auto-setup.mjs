#!/usr/bin/env node
/**
 * Zero-prompt setup: build, install the Hermes plugin, enable it, start the companion.
 *
 * Runs automatically after `npm install` (see package.json "postinstall") and can be
 * re-run any time with `npm run setup`.
 *
 * Opt out with HERMES_PRESENCE_SKIP_AUTOSETUP=1 (also skipped in CI).
 */
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const isWindows = process.platform === 'win32';
const log = (msg) => console.log(`[hermes-presence] ${msg}`);

function skip(reason) {
  log(`skipping auto-setup: ${reason}`);
  process.exit(0);
}

if (process.env.HERMES_PRESENCE_SKIP_AUTOSETUP === '1') skip('HERMES_PRESENCE_SKIP_AUTOSETUP=1');
if (process.env.CI) skip('CI environment');

function resolveHermesHome() {
  const explicit = process.env.HERMES_HOME?.trim();
  if (explicit) return path.resolve(explicit);
  if (isWindows) {
    const localAppData = process.env.LOCALAPPDATA || path.join(os.homedir(), 'AppData', 'Local');
    const candidate = path.join(localAppData, 'hermes');
    if (fs.existsSync(candidate)) return candidate;
  }
  return path.join(os.homedir(), '.hermes');
}

const hermesHome = resolveHermesHome();

if (!fs.existsSync(hermesHome)) {
  log(`Hermes home not found at ${hermesHome}; install Hermes first, then run "npm run setup".`);
  process.exit(0);
}

function run(command, args, options = {}) {
  if (isWindows) {
    return spawnSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', command, ...args], {
      stdio: 'inherit',
      windowsHide: true,
      ...options,
    });
  }
  return spawnSync(command, args, { stdio: 'inherit', ...options });
}

// 1. Build
const build = run('cargo', ['build', '--release'], { cwd: repoRoot });
if (build.status !== 0) {
  log('build failed; fix the errors above and run "cargo build --release" again.');
  process.exit(build.status ?? 1);
}

// 2. Install the Hermes plugin into the active profile
const sourceDir = path.join(repoRoot, 'integrations', 'hermes-plugin');
const targetDir = path.join(hermesHome, 'plugins', 'hermes-presence');
fs.mkdirSync(targetDir, { recursive: true });
for (const file of fs.readdirSync(sourceDir)) {
  if (file === '__pycache__') continue;
  fs.copyFileSync(path.join(sourceDir, file), path.join(targetDir, file));
}
// Path marker for the plugin's companion auto-start (UTF-8, no BOM)
fs.writeFileSync(path.join(targetDir, 'companion-path.txt'), repoRoot, 'utf8');
log(`plugin installed at ${targetDir}`);

// .env is optional (a shared default Discord Application ID is built in); create it so the
// file exists for anyone who later wants to tweak settings.
const envPath = path.join(repoRoot, '.env');
if (!fs.existsSync(envPath)) {
  const example = path.join(repoRoot, '.env.example');
  if (fs.existsSync(example)) {
    fs.copyFileSync(example, envPath);
    log('.env created from .env.example');
  }
}

// 3. Enable the plugin (Hermes plugins are opt-in)
const hermesBin = isWindows ? 'hermes.cmd' : 'hermes';
const enable = run('hermes', ['plugins', 'enable', 'hermes-presence'], { cwd: repoRoot });
if (enable.status === 0) {
  log('plugin enabled in Hermes');
} else {
  log('could not enable the plugin automatically; run: hermes plugins enable hermes-presence');
}

// 4. Start the companion in the background (single instance)
const binName = isWindows ? 'hermes-presence-personal.exe' : 'hermes-presence-personal';
const entrypoint = path.join(repoRoot, 'target', 'release', binName);
const pidFile = path.join(hermesHome, 'presence', 'companion.pid');
if (fs.existsSync(entrypoint)) {
  let alreadyRunning = false;
  try {
    if (fs.existsSync(pidFile)) {
      const pid = Number.parseInt(fs.readFileSync(pidFile, 'utf8').trim(), 10);
      process.kill(pid, 0);
      alreadyRunning = Number.isInteger(pid) && pid > 0;
    }
  } catch {
    alreadyRunning = false;
  }

  if (alreadyRunning) {
    log('companion already running');
  } else {
    const child = spawn(entrypoint, [], {
      cwd: repoRoot,
      detached: true,
      stdio: 'ignore',
      windowsHide: true,
      env: { ...process.env },
    });
    child.unref();
    try {
      fs.mkdirSync(path.dirname(pidFile), { recursive: true });
      fs.writeFileSync(pidFile, String(child.pid), 'utf8');
    } catch {
      // Non-fatal
    }
    log(`companion started (pid ${child.pid})`);
  }
}

log('done. Make sure Discord Desktop is running; presence appears within ~15 seconds.');