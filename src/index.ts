import fs from 'node:fs';
import path from 'node:path';
import { loadConfig, parseCliArgs, validateConfig } from './config.js';
import { mapSnapshotToPresence } from './discord/presence-mapper.js';
import { DiscordRpcManager } from './discord/rpc-client.js';
import { Logger } from './logger.js';
import { ActivityManager } from './state/activity-manager.js';
import { isPaused, setPaused } from './state/pause.js';

function isPidAlive(pid: number): boolean {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/** Refuse to run a second companion: two instances fight over the same Discord activity slot. */
function enforceSingleInstance(presenceFile: string): { acquired: boolean; release: () => void } {
  const dir = path.dirname(presenceFile);
  const lockPath = path.join(dir, 'companion.lock');
  const pidPath = path.join(dir, 'companion.pid');

  const release = () => {
    try {
      fs.unlinkSync(lockPath);
    } catch {
      // Already gone
    }
  };

  try {
    fs.mkdirSync(dir, { recursive: true });
  } catch {
    return { acquired: true, release: () => {} };
  }

  for (let attempt = 0; attempt < 2; attempt += 1) {
    try {
      // 'wx' is an atomic exclusive create: only one process can win the lock.
      const fd = fs.openSync(lockPath, 'wx');
      fs.writeSync(fd, JSON.stringify({ pid: process.pid, startedAtMs: Date.now() }));
      fs.closeSync(fd);
      try {
        fs.writeFileSync(pidPath, String(process.pid), 'utf8');
      } catch {
        // Non-fatal
      }
      return { acquired: true, release };
    } catch (err) {
      const code = (err as NodeJS.ErrnoException).code;
      if (code !== 'EEXIST') {
        return { acquired: true, release: () => {} };
      }
      let holder = 0;
      try {
        const raw = JSON.parse(fs.readFileSync(lockPath, 'utf8')) as { pid?: number };
        holder = typeof raw.pid === 'number' ? raw.pid : 0;
      } catch {
        holder = 0;
      }
      if (holder && holder !== process.pid && isPidAlive(holder)) {
        return { acquired: false, release: () => {} };
      }
      // Stale lock from a crashed run
      try {
        fs.unlinkSync(lockPath);
      } catch {
        // Race with another starter; loop once more
      }
    }
  }

  return { acquired: false, release: () => {} };
}

function printHelp(): void {
  console.log(`
hermes-presence-personal - Discord Rich Presence companion for Hermes Agent

Usage:
  npm start -- [options]
  node dist/index.js [options]

Options:
  --client-id <id>       Discord Application Client ID
  --hermes-home <path>   Hermes home directory (default: %LOCALAPPDATA%\\hermes)
  --env <path>           Path to custom .env file
  --poll-interval <ms>   Polling interval in milliseconds (min 500, default 2000)
  --profile <name>       Only display activity from the specified Hermes profile
  --stealth              Enable full stealth privacy mode
  --dry-run, -n          Simulate activity & presence without connecting to Discord
  --verbose, -v          Enable debug logging
  --help, -h             Show this help message

Commands:
  pause                  Hide the Discord activity and keep the companion running
  resume                 Show the activity again
  status                 Print whether presence is paused
`);
}

async function main(): Promise<void> {
  const argv = process.argv.slice(2);
  const cli = parseCliArgs(argv);
  if (cli.help) {
    printHelp();
    process.exit(0);
  }

  const config = loadConfig(argv);
  const logger = new Logger(config.logLevel);

  const command = argv.find((arg) => ['pause', 'resume', 'status'].includes(arg));
  if (command) {
    if (command === 'pause') {
      setPaused(config.presenceFile, true);
      logger.info('Presence paused — activity will be hidden within a few seconds.');
    } else if (command === 'resume') {
      setPaused(config.presenceFile, false);
      logger.info('Presence resumed.');
    } else {
      logger.info(isPaused(config.presenceFile) ? 'Presence is PAUSED' : 'Presence is ACTIVE');
    }
    process.exit(0);
  }
  const errors = validateConfig(config);

  if (errors.length > 0) {
    for (const err of errors) {
      logger.error(err);
    }
    process.exit(1);
  }

  logger.info('Starting hermes-presence-personal', {
    hermesHome: config.hermesHome,
    pollIntervalMs: config.pollIntervalMs,
    dryRun: config.dryRun,
    stealthMode: config.privacy.stealthMode,
  });

  const activityManager = new ActivityManager(config, logger);
  const rpcManager = new DiscordRpcManager(config, logger);

  const lock = config.dryRun
    ? { acquired: true, release: () => {} }
    : enforceSingleInstance(config.presenceFile);

  if (!lock.acquired) {
    logger.warn('Another hermes-presence companion is already running; exiting.');
    process.exit(0);
  }

  await rpcManager.start();

  let pausedState = false;

  const tick = async (): Promise<void> => {
    try {
      const paused = isPaused(config.presenceFile);
      if (paused !== pausedState) {
        pausedState = paused;
        if (paused) {
          logger.info('Presence paused — clearing Discord activity');
          await rpcManager.clearPresence();
        } else {
          logger.info('Presence resumed');
        }
      }
      if (paused) {
        return;
      }

      const snapshot = activityManager.collect();
      const payload = mapSnapshotToPresence(snapshot, config);
      await rpcManager.updatePresence(payload);
    } catch (err) {
      logger.error('Polling tick error', {
        error: err instanceof Error ? err.message : String(err),
      });
    }
  };

  await tick();

  if (config.dryRun && argv.includes('--once')) {
    await rpcManager.stop();
    return;
  }

  const timer = setInterval(() => {
    void tick();
  }, config.pollIntervalMs);

  const shutdown = async (signal: string): Promise<void> => {
    logger.info(`Received ${signal}, shutting down`);
    clearInterval(timer);
    await rpcManager.stop();
    lock.release();
    process.exit(0);
  };

  process.on('exit', () => lock.release());
  process.on('SIGINT', () => {
    void shutdown('SIGINT');
  });
  process.on('SIGTERM', () => {
    void shutdown('SIGTERM');
  });
}

void main();
