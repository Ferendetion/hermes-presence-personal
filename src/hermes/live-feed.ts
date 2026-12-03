import fs from 'node:fs';
import type { ActivityKind, LiveFeedState } from '../types.js';
import type { Logger } from '../logger.js';

const VALID_ACTIVITIES: ReadonlySet<ActivityKind> = new Set([
  'thinking',
  'terminal',
  'reading',
  'writing',
  'browser',
  'tool',
  'idle',
  'completed',
  'error',
]);

export function readLiveFeed(
  filePath: string,
  ttlSeconds: number,
  nowMs: number = Date.now(),
  logger?: Logger,
): LiveFeedState | null {
  try {
    if (!fs.existsSync(filePath)) {
      return null;
    }
    const raw = fs.readFileSync(filePath, 'utf8');
    if (!raw.trim()) {
      return null;
    }
    const parsed = JSON.parse(raw) as Partial<LiveFeedState>;
    if (!parsed || typeof parsed !== 'object') {
      return null;
    }
    if (typeof parsed.updatedAtMs !== 'number' || !Number.isFinite(parsed.updatedAtMs)) {
      return null;
    }
    if (nowMs - parsed.updatedAtMs > ttlSeconds * 1000) {
      return null;
    }
    const activity = parsed.activity;
    if (!activity || !VALID_ACTIVITIES.has(activity)) {
      return null;
    }
    return {
      version: typeof parsed.version === 'number' ? parsed.version : 1,
      source: parsed.source === 'gateway-hook' ? 'gateway-hook' : 'plugin',
      event: typeof parsed.event === 'string' ? parsed.event : 'unknown',
      activity,
      sessionId: typeof parsed.sessionId === 'string' ? parsed.sessionId : undefined,
      profileName: typeof parsed.profileName === 'string' ? parsed.profileName : undefined,
      platform: typeof parsed.platform === 'string' ? parsed.platform : undefined,
      model: typeof parsed.model === 'string' ? parsed.model : undefined,
      provider: typeof parsed.provider === 'string' ? parsed.provider : undefined,
      toolName: typeof parsed.toolName === 'string' ? parsed.toolName : undefined,
      iteration: typeof parsed.iteration === 'number' ? parsed.iteration : undefined,
      errorCode: typeof parsed.errorCode === 'string' ? parsed.errorCode : undefined,
      startedAtMs: typeof parsed.startedAtMs === 'number' ? parsed.startedAtMs : undefined,
      pid: typeof parsed.pid === 'number' ? parsed.pid : undefined,
      updatedAtMs: parsed.updatedAtMs,
    };
  } catch (err) {
    logger?.debug('Failed to read live presence feed', {
      error: err instanceof Error ? err.message : String(err),
    });
    return null;
  }
}
