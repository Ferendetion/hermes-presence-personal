import fs from 'node:fs';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import type { Logger } from '../logger.js';
import type { SqliteSessionRecord } from '../types.js';

export interface ProfileDbTarget {
  profileName: string;
  dbPath: string;
}

export function discoverProfileDatabases(
  hermesHome: string,
  includeProfiles: string[] = [],
  excludedProfiles: string[] = [],
): ProfileDbTarget[] {
  const targets: ProfileDbTarget[] = [];
  const defaultDb = path.join(hermesHome, 'state.db');
  if (fs.existsSync(defaultDb)) {
    targets.push({ profileName: 'default', dbPath: defaultDb });
  }

  const profilesDir = path.join(hermesHome, 'profiles');
  if (fs.existsSync(profilesDir)) {
    try {
      const entries = fs.readdirSync(profilesDir, { withFileTypes: true });
      for (const entry of entries) {
        if (!entry.isDirectory()) continue;
        const dbPath = path.join(profilesDir, entry.name, 'state.db');
        if (fs.existsSync(dbPath)) {
          targets.push({ profileName: entry.name, dbPath });
        }
      }
    } catch {
      // Ignore unreadable profiles dir
    }
  }

  const includeSet = new Set(includeProfiles.map((p) => p.toLowerCase()));
  const excludeSet = new Set(excludedProfiles.map((p) => p.toLowerCase()));

  return targets.filter((t) => {
    const key = t.profileName.toLowerCase();
    if (includeSet.size > 0 && !includeSet.has(key)) {
      return false;
    }
    if (excludeSet.has(key)) {
      return false;
    }
    return true;
  });
}

function getTableColumns(db: DatabaseSync, tableName: string): Set<string> {
  const rows = db.prepare(`PRAGMA table_info(${tableName})`).all() as Array<{ name?: string }>;
  return new Set(rows.map((r) => r.name).filter((n): n is string => typeof n === 'string'));
}

function parseSessionEffort(modelConfig: unknown): string | null {
  if (typeof modelConfig !== 'string' || modelConfig.trim() === '') return null;
  try {
    const parsed = JSON.parse(modelConfig) as Record<string, unknown>;
    const reasoning = parsed.reasoning_config as Record<string, unknown> | undefined;
    if (reasoning && reasoning.enabled === false) return null;
    const raw =
      (reasoning?.effort as unknown) ??
      (reasoning?.level as unknown) ??
      (parsed.reasoning_effort as unknown);
    if (typeof raw !== 'string') return null;
    const cleaned = raw.trim().toLowerCase();
    return cleaned === '' ? null : cleaned;
  } catch {
    return null;
  }
}

function toMs(epochSeconds: unknown, fallbackMs: number): number {
  if (typeof epochSeconds === 'number' && Number.isFinite(epochSeconds) && epochSeconds > 0) {
    return epochSeconds > 1e12 ? epochSeconds : Math.round(epochSeconds * 1000);
  }
  return fallbackMs;
}

export function queryProfileDatabase(
  target: ProfileDbTarget,
  staleSessionSeconds: number,
  nowMs: number = Date.now(),
  logger?: Logger,
): SqliteSessionRecord[] {
  let db: DatabaseSync | null = null;
  try {
    db = new DatabaseSync(target.dbPath, { readOnly: true });
    const sessionCols = getTableColumns(db, 'sessions');
    if (!sessionCols.has('id') || !sessionCols.has('started_at')) {
      return [];
    }

    const selectCols = [
      'id',
      sessionCols.has('source') ? 'source' : `'unknown' AS source`,
      sessionCols.has('model') ? 'model' : 'NULL AS model',
      sessionCols.has('billing_provider') ? 'billing_provider' : 'NULL AS billing_provider',
      sessionCols.has('profile_name') ? 'profile_name' : 'NULL AS profile_name',
      sessionCols.has('title') ? 'title' : 'NULL AS title',
      sessionCols.has('git_branch') ? 'git_branch' : 'NULL AS git_branch',
      'started_at',
      sessionCols.has('ended_at') ? 'ended_at' : 'NULL AS ended_at',
      sessionCols.has('last_activity_at') ? 'last_activity_at' : 'NULL AS last_activity_at',
      sessionCols.has('last_activity_description')
        ? 'last_activity_description'
        : 'NULL AS last_activity_description',
      sessionCols.has('tool_call_count') ? 'tool_call_count' : '0 AS tool_call_count',
      sessionCols.has('input_tokens') ? 'input_tokens' : '0 AS input_tokens',
      sessionCols.has('output_tokens') ? 'output_tokens' : '0 AS output_tokens',
      sessionCols.has('model_config') ? 'model_config' : 'NULL AS model_config',
    ];

    const cutoffEpochSec = (nowMs - staleSessionSeconds * 1000) / 1000;
    const activityExpr = sessionCols.has('last_activity_at')
      ? 'COALESCE(last_activity_at, started_at)'
      : 'started_at';

    const whereEnded = sessionCols.has('ended_at') ? 'ended_at IS NULL AND ' : '';
    const sql = `
      SELECT ${selectCols.join(', ')}
      FROM sessions
      WHERE ${whereEnded}${activityExpr} >= ?
      ORDER BY ${activityExpr} DESC
      LIMIT 10
    `;

    const rows = db.prepare(sql).all(cutoffEpochSec) as Array<Record<string, unknown>>;
    if (rows.length === 0) {
      return [];
    }

    const msgCols = getTableColumns(db, 'messages');
    const canQueryMessages = msgCols.has('session_id') && msgCols.has('role');

    return rows.map((row) => {
      const id = String(row.id);
      const startedAtMs = toMs(row.started_at, nowMs);
      const lastActivityAtMs = toMs(row.last_activity_at ?? row.started_at, startedAtMs);

      let latestToolName: string | null = null;
      let latestRole: string | null = null;

      if (canQueryMessages) {
        try {
          const toolCol = msgCols.has('tool_name') ? 'tool_name' : 'NULL AS tool_name';
          const orderCol = msgCols.has('timestamp') ? 'timestamp' : 'id';
          const latestMsg = db!
            .prepare(
              `SELECT role, ${toolCol} FROM messages WHERE session_id = ? ORDER BY ${orderCol} DESC LIMIT 1`,
            )
            .get(id) as { role?: unknown; tool_name?: unknown } | undefined;

          if (latestMsg) {
            latestRole = typeof latestMsg.role === 'string' ? latestMsg.role : null;
            latestToolName = typeof latestMsg.tool_name === 'string' ? latestMsg.tool_name : null;
          }
        } catch {
          // Non-fatal: message metadata is optional
        }
      }

      const dbProfile =
        typeof row.profile_name === 'string' && row.profile_name.trim() !== ''
          ? row.profile_name.trim()
          : target.profileName;

      return {
        id,
        source: typeof row.source === 'string' ? row.source : 'unknown',
        model: typeof row.model === 'string' && row.model.trim() !== '' ? row.model.trim() : null,
        provider:
          typeof row.billing_provider === 'string' && row.billing_provider.trim() !== ''
            ? row.billing_provider.trim()
            : null,
        profileName: dbProfile,
        title: typeof row.title === 'string' && row.title.trim() !== '' ? row.title.trim() : null,
        gitBranch:
          typeof row.git_branch === 'string' && row.git_branch.trim() !== ''
            ? row.git_branch.trim()
            : null,
        startedAtMs,
        endedAtMs: row.ended_at != null ? toMs(row.ended_at, nowMs) : null,
        lastActivityAtMs,
        lastActivityDescription:
          typeof row.last_activity_description === 'string'
            ? row.last_activity_description
            : null,
        toolCallCount: typeof row.tool_call_count === 'number' ? row.tool_call_count : 0,
        inputTokens: typeof row.input_tokens === 'number' ? row.input_tokens : 0,
        outputTokens: typeof row.output_tokens === 'number' ? row.output_tokens : 0,
        latestToolName,
        latestRole,
        effort: parseSessionEffort(row.model_config),
      };
    });
  } catch (err) {
    logger?.debug('SQLite read-only scan failed', {
      dbPath: target.dbPath,
      error: err instanceof Error ? err.message : String(err),
    });
    return [];
  } finally {
    try {
      db?.close();
    } catch {
      // Ignore close error
    }
  }
}

export function scanAllProfileDatabases(
  hermesHome: string,
  includeProfiles: string[],
  excludedProfiles: string[],
  staleSessionSeconds: number,
  nowMs: number = Date.now(),
  logger?: Logger,
): SqliteSessionRecord[] {
  const targets = discoverProfileDatabases(hermesHome, includeProfiles, excludedProfiles);
  const allSessions: SqliteSessionRecord[] = [];
  for (const target of targets) {
    const sessions = queryProfileDatabase(target, staleSessionSeconds, nowMs, logger);
    allSessions.push(...sessions);
  }
  allSessions.sort((a, b) => b.lastActivityAtMs - a.lastActivityAtMs);
  return allSessions;
}
