import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import dotenv from 'dotenv';
import type { AppConfig, LogLevel } from './types.js';

/**
 * Shared default Discord Application ID shipped with this project.
 *
 * Discord requires *some* Application ID for the local RPC handshake, but the ID is
 * just a public display identifier — no secret, no per-user quota. Shipping a default
 * lets anyone who clones the repo connect to Discord without creating their own app.
 * Set DISCORD_CLIENT_ID in .env to override it with your own application.
 */
export const DEFAULT_DISCORD_CLIENT_ID = '1577330281378095155';
export const PLACEHOLDER_CLIENT_ID = 'YOUR_DISCORD_APPLICATION_ID';

function parseBool(value: string | undefined, fallback: boolean): boolean {
  if (value === undefined || value.trim() === '') return fallback;
  const normalized = value.trim().toLowerCase();
  if (['1', 'true', 'yes', 'on'].includes(normalized)) return true;
  if (['0', 'false', 'no', 'off'].includes(normalized)) return false;
  return fallback;
}

function parseIntBounded(value: string | undefined, fallback: number, min: number): number {
  if (value === undefined || value.trim() === '') return fallback;
  const parsed = Number.parseInt(value.trim(), 10);
  if (!Number.isFinite(parsed) || parsed < min) return fallback;
  return parsed;
}

function parseCsv(value: string | undefined): string[] {
  if (!value || value.trim() === '') return [];
  return value
    .split(',')
    .map((item) => item.trim())
    .filter((item) => item.length > 0);
}

function parseAssetMap(value: string | undefined): Record<string, string> {
  if (!value || value.trim() === '') return {};
  const trimmed = value.trim();
  if (trimmed.startsWith('{')) {
    try {
      const parsed = JSON.parse(trimmed) as Record<string, unknown>;
      const out: Record<string, string> = {};
      for (const [k, v] of Object.entries(parsed)) {
        if (typeof v === 'string' && v.trim() !== '') {
          out[k.trim().toLowerCase()] = v.trim();
        }
      }
      return out;
    } catch {
      return {};
    }
  }
  const out: Record<string, string> = {};
  for (const pair of trimmed.split(',')) {
    const eqIdx = pair.indexOf('=');
    if (eqIdx > 0) {
      const k = pair.slice(0, eqIdx).trim().toLowerCase();
      const v = pair.slice(eqIdx + 1).trim();
      if (k && v) out[k] = v;
    }
  }
  return out;
}

function parseLogLevel(value: string | undefined, fallback: LogLevel): LogLevel {
  const normalized = (value ?? '').trim().toLowerCase();
  if (normalized === 'debug' || normalized === 'info' || normalized === 'warn' || normalized === 'error') {
    return normalized;
  }
  return fallback;
}

export function resolveDefaultHermesHome(env: NodeJS.ProcessEnv = process.env): string {
  if (env.HERMES_HOME && env.HERMES_HOME.trim() !== '') {
    return path.resolve(env.HERMES_HOME.trim());
  }
  if (process.platform === 'win32') {
    const localAppData = env.LOCALAPPDATA || path.join(os.homedir(), 'AppData', 'Local');
    const winDefault = path.join(localAppData, 'hermes');
    if (fs.existsSync(winDefault)) {
      return winDefault;
    }
  }
  return path.join(os.homedir(), '.hermes');
}

export interface CliArgs {
  envPath?: string;
  clientId?: string;
  hermesHome?: string;
  pollIntervalMs?: number;
  profile?: string;
  verbose?: boolean;
  dryRun?: boolean;
  stealth?: boolean;
  help?: boolean;
}

export function parseCliArgs(argv: string[]): CliArgs {
  const args: CliArgs = {};
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    const next = argv[i + 1];
    switch (token) {
      case '--env':
        if (next) {
          args.envPath = next;
          i += 1;
        }
        break;
      case '--client-id':
        if (next) {
          args.clientId = next;
          i += 1;
        }
        break;
      case '--hermes-home':
        if (next) {
          args.hermesHome = next;
          i += 1;
        }
        break;
      case '--poll-interval':
        if (next) {
          const ms = Number.parseInt(next, 10);
          if (Number.isFinite(ms) && ms >= 500) {
            args.pollIntervalMs = ms;
          }
          i += 1;
        }
        break;
      case '--profile':
        if (next) {
          args.profile = next;
          i += 1;
        }
        break;
      case '--verbose':
      case '-v':
        args.verbose = true;
        break;
      case '--dry-run':
      case '-n':
        args.dryRun = true;
        break;
      case '--stealth':
        args.stealth = true;
        break;
      case '--help':
      case '-h':
        args.help = true;
        break;
      default:
        break;
    }
  }
  return args;
}

export function loadConfig(argv: string[] = process.argv.slice(2), env: NodeJS.ProcessEnv = process.env): AppConfig {
  const cli = parseCliArgs(argv);
  const envFile = cli.envPath ? path.resolve(cli.envPath) : path.resolve(process.cwd(), '.env');
  if (fs.existsSync(envFile)) {
    dotenv.config({ path: envFile, override: false });
  }

  const hermesHome = cli.hermesHome
    ? path.resolve(cli.hermesHome)
    : resolveDefaultHermesHome(env);

  const presenceFile =
    env.HERMES_PRESENCE_FILE && env.HERMES_PRESENCE_FILE.trim() !== ''
      ? path.resolve(env.HERMES_PRESENCE_FILE.trim())
      : path.join(hermesHome, 'presence', 'live-state.json');

  const includeProfiles = cli.profile
    ? [cli.profile.trim()].filter(Boolean)
    : parseCsv(env.INCLUDE_PROFILES);

  const excludedProfiles = parseCsv(env.EXCLUDED_PROFILES ?? 'routing-agent,hermes-admin');

  const dryRun = Boolean(cli.dryRun || parseBool(env.DRY_RUN, false));
  const logLevel: LogLevel = cli.verbose ? 'debug' : parseLogLevel(env.LOG_LEVEL, 'info');

  return {
    discordClientId: (cli.clientId ?? env.DISCORD_CLIENT_ID ?? '').trim() || DEFAULT_DISCORD_CLIENT_ID,
    hermesHome,
    presenceFile,
    pollIntervalMs: cli.pollIntervalMs ?? parseIntBounded(env.POLL_INTERVAL_MS, 2000, 500),
    rpcMinUpdateIntervalMs: parseIntBounded(env.RPC_MIN_UPDATE_INTERVAL_MS, 15000, 1000),
    staleSessionSeconds: parseIntBounded(env.STALE_SESSION_SECONDS, 1800, 30),
    liveFeedTtlSeconds: parseIntBounded(env.LIVE_FEED_TTL_SECONDS, 45, 5),
    logLevel,
    includeProfiles,
    excludedProfiles,
    privacy: {
      stealthMode: Boolean(cli.stealth || parseBool(env.PRIVACY_STEALTH_MODE, false)),
      hideSessionTitle: parseBool(env.PRIVACY_HIDE_SESSION_TITLE, true),
      hideModel: parseBool(env.PRIVACY_HIDE_MODEL, false),
      hideTool: parseBool(env.PRIVACY_HIDE_TOOL, false),
      hideGitBranch: parseBool(env.PRIVACY_HIDE_GIT_BRANCH, true),
      hideTokens: parseBool(env.PRIVACY_HIDE_TOKENS, true),
      hideRepo: parseBool(env.PRIVACY_HIDE_REPO, true),
    },
    display: {
      appName: (env.RPC_APP_NAME ?? 'Hermes Agent').trim() || 'Hermes Agent',
      largeImageKey: (
        env.RPC_LARGE_IMAGE_KEY ?? 'https://files.catbox.moe/av2xhh.png'
      ).trim(),
      largeImageText: (env.RPC_LARGE_IMAGE_TEXT ?? 'Hermes Agent').trim(),
      smallImageKey: (
        env.RPC_SMALL_IMAGE_KEY ?? 'https://files.catbox.moe/av2xhh.png'
      ).trim(),
      modelIconsEnabled: parseBool(env.RPC_MODEL_ICONS_ENABLED, true),
      modelAssetMap: parseAssetMap(env.RPC_MODEL_ASSET_MAP),
      showEffort: parseBool(env.RPC_SHOW_EFFORT, true),
      idleText: (env.RPC_IDLE_TEXT ?? 'Idle — waiting for tasks').trim(),
      showElapsedTime: parseBool(env.RPC_SHOW_ELAPSED_TIME, true),
      repoButtonLabel: (env.RPC_REPO_BUTTON_LABEL ?? 'View Project').trim() || 'View Project',
      repoUrl: (env.RPC_REPO_URL ?? '').trim(),
    },
    dryRun,
  };
}

export function validateConfig(config: AppConfig): string[] {
  const errors: string[] = [];
  if (!config.dryRun) {
    if (config.discordClientId === PLACEHOLDER_CLIENT_ID) {
      errors.push(
        'DISCORD_CLIENT_ID is still the placeholder. Remove it to use the shared default, or set your own Application ID.',
      );
    } else if (!/^\d{17,21}$/.test(config.discordClientId)) {
      errors.push('DISCORD_CLIENT_ID must be a numeric Discord Application ID (17-21 digits).');
    }
  }
  if (config.display.repoUrl && !/^https?:\/\//i.test(config.display.repoUrl)) {
    errors.push('RPC_REPO_URL must start with http:// or https://.');
  }
  return errors;
}
