import fs from 'node:fs';
import path from 'node:path';
import { loadConfig, parseCliArgs, validateConfig } from './config.js';
import { mapSnapshotToPresence } from './discord/presence-mapper.js';
import { DiscordRpcManager } from './discord/rpc-client.js';
import { Logger } from './logger.js';
import { ActivityManager } from './state/activity-manager.js';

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
function enforceSingleInstance(presenceFile: string): boolean {
  const pidFile = path.join(path.dirname(presenceFile), 'companion.pid');
  try {
    if (fs.existsSync(pidFile)) {
      const pid = Number.parseInt(fs.readFileSync(pidFile, 'utf8').trim(), 10);
      if (pid !== process.pid && isPidAlive(pid)) {
        return false;
      }
    }
    fs.mkdirSync(path.dirname(pidFile), { recursive: true });
    fs.writeFileSync(pidFile, String(process.pid), 'utf8');
  } catch {
    // Non-fatal: continue without locking
  }
  return true;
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

  if (!config.dryRun && !enforceSingleInstance(config.presenceFile)) {
    logger.warn('Another hermes-presence companion is already running; exiting.');
    process.exit(0);
  }

  await rpcManager.start();

  const tick = async (): Promise<void> => {
    try {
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
    process.exit(0);
  };

  process.on('SIGINT', () => {
    void shutdown('SIGINT');
  });
  process.on('SIGTERM', () => {
    void shutdown('SIGTERM');
  });
}

void main();
