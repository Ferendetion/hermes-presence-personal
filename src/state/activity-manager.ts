import fs from 'node:fs';
import path from 'node:path';
import { readEffort } from '../hermes/effort.js';
import { readLiveFeed } from '../hermes/live-feed.js';
import { scanAllProfileDatabases } from '../hermes/sqlite-monitor.js';
import { classifyTool } from '../hermes/tool-classifier.js';
import type { Logger } from '../logger.js';
import type {
  ActivityKind,
  ActivitySnapshot,
  AppConfig,
  LastActivity,
  SqliteSessionRecord,
} from '../types.js';

function applyPrivacy(snapshot: ActivitySnapshot, config: AppConfig): ActivitySnapshot {
  const p = config.privacy;
  if (p.stealthMode) {
    return {
      ...snapshot,
      profileName: 'default',
      platform: null,
      model: null,
      provider: null,
      toolName: null,
      toolLabel: snapshot.kind === 'idle' ? null : 'Working on a task',
      toolEmoji: snapshot.kind === 'idle' ? '💤' : '🤖',
      sessionTitle: null,
      gitBranch: null,
      inputTokens: null,
      outputTokens: null,
      lastActivity: snapshot.lastActivity
        ? {
            kind: snapshot.lastActivity.kind,
            toolLabel: 'Working on a task',
            toolEmoji: '🤖',
            model: null,
            provider: null,
          }
        : null,
    };
  }

  return {
    ...snapshot,
    sessionTitle: p.hideSessionTitle ? null : snapshot.sessionTitle,
    model: p.hideModel ? null : snapshot.model,
    provider: p.hideModel ? null : snapshot.provider,
    toolName: p.hideTool ? null : snapshot.toolName,
    toolLabel: p.hideTool ? null : snapshot.toolLabel,
    toolEmoji: p.hideTool ? null : snapshot.toolEmoji,
    gitBranch: p.hideGitBranch ? null : snapshot.gitBranch,
    inputTokens: p.hideTokens ? null : snapshot.inputTokens,
    outputTokens: p.hideTokens ? null : snapshot.outputTokens,
    lastActivity:
      (p.hideTool || p.hideModel) && snapshot.lastActivity
        ? {
            ...snapshot.lastActivity,
            toolLabel: p.hideTool ? null : snapshot.lastActivity.toolLabel,
            toolEmoji: p.hideTool ? null : snapshot.lastActivity.toolEmoji,
            model: p.hideModel ? null : snapshot.lastActivity.model,
            provider: p.hideModel ? null : snapshot.lastActivity.provider,
          }
        : snapshot.lastActivity,
  };
}

function inferKindFromSqlite(session: SqliteSessionRecord, nowMs: number): ActivityKind {
  const ageMs = nowMs - session.lastActivityAtMs;
  if (ageMs > 120_000) {
    return 'idle';
  }
  if (session.latestToolName) {
    return classifyTool(session.latestToolName).kind;
  }
  if (session.latestRole === 'user') {
    return 'thinking';
  }
  if (session.latestRole === 'assistant') {
    return ageMs < 15_000 ? 'thinking' : 'idle';
  }
  return 'thinking';
}

export class ActivityManager {
  private readonly config: AppConfig;
  private readonly logger?: Logger;
  private anchorStartedAtMs: number | null = null;
  private anchorPid: number | null = null;
  private readonly anchorFile: string;
  private readonly lastActivityFile: string;
  private lastActivity: LastActivity | null;
  private effortCache: string | null = null;
  private effortCacheAtMs = 0;

  constructor(config: AppConfig, logger?: Logger) {
    this.config = config;
    this.logger = logger;
    this.anchorFile = path.join(path.dirname(config.presenceFile), 'anchor.json');
    this.lastActivityFile = path.join(path.dirname(config.presenceFile), 'last-activity.json');
    const stored = this.readPersistedAnchor();
    this.anchorStartedAtMs = stored.startedAtMs;
    this.anchorPid = stored.pid;
    this.lastActivity = this.readPersistedLastActivity();
  }

  private readPersistedLastActivity(): LastActivity | null {
    try {
      if (!fs.existsSync(this.lastActivityFile)) return null;
      const raw = JSON.parse(fs.readFileSync(this.lastActivityFile, 'utf8')) as Partial<LastActivity>;
      if (typeof raw.kind === 'string') {
        return {
          kind: raw.kind as ActivityKind,
          toolLabel: typeof raw.toolLabel === 'string' ? raw.toolLabel : null,
          toolEmoji: typeof raw.toolEmoji === 'string' ? raw.toolEmoji : null,
          model: typeof raw.model === 'string' ? raw.model : null,
          provider: typeof raw.provider === 'string' ? raw.provider : null,
        };
      }
    } catch {
      // Ignore corrupt cache
    }
    return null;
  }

  private rememberActivity(
    kind: ActivityKind,
    toolLabel: string | null,
    toolEmoji: string | null,
    model: string | null = null,
    provider: string | null = null,
  ): LastActivity {
    if (kind === 'idle') {
      return this.lastActivity ?? { kind, toolLabel, toolEmoji, model, provider };
    }
    const previous = this.lastActivity;
    const nextModel = model ?? previous?.model ?? null;
    const nextProvider = provider ?? previous?.provider ?? null;
    if (
      previous &&
      previous.kind === kind &&
      previous.toolLabel === toolLabel &&
      previous.toolEmoji === toolEmoji &&
      previous.model === nextModel &&
      previous.provider === nextProvider
    ) {
      return previous;
    }
    const next: LastActivity = {
      kind,
      toolLabel,
      toolEmoji,
      model: nextModel,
      provider: nextProvider,
    };
    this.lastActivity = next;
    try {
      fs.mkdirSync(path.dirname(this.lastActivityFile), { recursive: true });
      const tmp = `${this.lastActivityFile}.tmp`;
      fs.writeFileSync(tmp, JSON.stringify(next), 'utf8');
      fs.renameSync(tmp, this.lastActivityFile);
    } catch {
      // Non-fatal
    }
    return next;
  }

  private readPersistedAnchor(): { startedAtMs: number | null; pid: number | null } {
    try {
      if (!fs.existsSync(this.anchorFile)) return { startedAtMs: null, pid: null };
      const raw = JSON.parse(fs.readFileSync(this.anchorFile, 'utf8')) as {
        startedAtMs?: unknown;
        pid?: unknown;
      };
      return {
        startedAtMs:
          typeof raw.startedAtMs === 'number' && Number.isFinite(raw.startedAtMs)
            ? raw.startedAtMs
            : null,
        pid: typeof raw.pid === 'number' ? raw.pid : null,
      };
    } catch {
      // Ignore corrupt anchor file
    }
    return { startedAtMs: null, pid: null };
  }

  private persistAnchor(startedAtMs: number, pid: number | null = this.anchorPid): void {
    try {
      fs.mkdirSync(path.dirname(this.anchorFile), { recursive: true });
      const tmp = `${this.anchorFile}.tmp`;
      fs.writeFileSync(tmp, JSON.stringify({ startedAtMs, pid }), 'utf8');
      fs.renameSync(tmp, this.anchorFile);
    } catch {
      // Non-fatal: timer keeps working in memory
    }
  }

  private resolveSteadyStartMs(candidateMs: number | null | undefined, nowMs: number): number {
    if (this.anchorStartedAtMs === null) {
      this.anchorStartedAtMs =
        typeof candidateMs === 'number' && Number.isFinite(candidateMs) ? candidateMs : nowMs;
      this.persistAnchor(this.anchorStartedAtMs);
    }
    return this.anchorStartedAtMs;
  }

  /**
   * Live sources (Hermes plugin / gateway hook) own the timer origin: it is stamped once
   * when the Hermes process boots, so session and model switches keep the same elapsed time
   * while a real Hermes restart starts a fresh one.
   */
  /**
   * One timer, never reset. Hermes can report several boot stamps (CLI + Gateway
   * processes, restarts), so only an *earlier* stamp is adopted — the card can never
   * jump forward or start a second clock.
   */
  private applyAnchor(
    candidateMs: number | null | undefined,
    pid: number | null | undefined,
    nowMs: number,
  ): number {
    const hasCandidate = typeof candidateMs === 'number' && Number.isFinite(candidateMs);
    // Ignore clock-skewed future stamps: they would render the timer as a fresh 00:00.
    if (hasCandidate && (candidateMs as number) > nowMs + 60_000) {
      return this.resolveSteadyStartMs(null, nowMs);
    }

    if (!hasCandidate) {
      return this.resolveSteadyStartMs(null, nowMs);
    }

    const nextPid = typeof pid === 'number' && pid > 0 ? pid : null;

    // Anchor written by an older version (no pid recorded): adopt the pid, keep the clock.
    if (this.anchorStartedAtMs !== null && this.anchorPid === null && nextPid !== null) {
      this.anchorPid = nextPid;
      this.persistAnchor(this.anchorStartedAtMs, nextPid);
      return this.anchorStartedAtMs;
    }

    // Same Hermes process (session/agent/model switches included): never move the clock.
    if (this.anchorPid !== null && nextPid === this.anchorPid) {
      return this.resolveSteadyStartMs(null, nowMs);
    }

    // A different process: the timer resets only if the previous one is really gone
    // (that is a restart). A parallel process (gateway, second CLI, other profile) does not.
    if (this.anchorPid !== null && nextPid !== null && this.isProcessAlive(this.anchorPid)) {
      return this.resolveSteadyStartMs(null, nowMs);
    }

    this.anchorStartedAtMs = candidateMs as number;
    this.anchorPid = nextPid;
    this.persistAnchor(this.anchorStartedAtMs, nextPid);
    return this.anchorStartedAtMs;
  }

  private isProcessAlive(pid: number): boolean {
    try {
      process.kill(pid, 0);
      return true;
    } catch {
      return false;
    }
  }

  /** Cached reasoning-effort lookup (config.yaml changes are picked up within 5s). */
  private effortLevel(): string | null {
    const now = Date.now();
    if (this.effortCache && now - this.effortCacheAtMs < 5000) {
      return this.effortCache;
    }
    const info = readEffort(this.config.hermesHome);
    this.effortCache = info.level;
    this.effortCacheAtMs = now;
    if (info.source === 'none') {
      this.logger?.debug('No reasoning effort found in Hermes config');
    }
    return this.effortCache;
  }

  collect(nowMs: number = Date.now()): ActivitySnapshot {
    const live = readLiveFeed(
      this.config.presenceFile,
      this.config.liveFeedTtlSeconds,
      nowMs,
      this.logger,
    );

    const sqliteSessions = scanAllProfileDatabases(
      this.config.hermesHome,
      this.config.includeProfiles,
      this.config.excludedProfiles,
      this.config.staleSessionSeconds,
      nowMs,
      this.logger,
    );

    const matchingSqlite = live?.sessionId
      ? sqliteSessions.find((s) => s.id === live.sessionId) ?? sqliteSessions[0]
      : sqliteSessions[0];

    if (live) {
      const profileAllowed =
        this.config.includeProfiles.length === 0 ||
        this.config.includeProfiles.some(
          (p) => p.toLowerCase() === (live.profileName ?? 'default').toLowerCase(),
        );
      const profileExcluded = this.config.excludedProfiles.some(
        (p) => p.toLowerCase() === (live.profileName ?? 'default').toLowerCase(),
      );

      if (profileAllowed && !profileExcluded) {
        const toolMeta = live.toolName ? classifyTool(live.toolName) : null;
        const kind: ActivityKind =
          live.activity === 'tool' && toolMeta ? toolMeta.kind : live.activity;

        const snapshot: ActivitySnapshot = {
          kind,
          profileName: live.profileName ?? matchingSqlite?.profileName ?? 'default',
          platform: live.platform ?? matchingSqlite?.source ?? null,
          model: live.model ?? matchingSqlite?.model ?? null,
          provider: live.provider ?? matchingSqlite?.provider ?? null,
          toolName: live.toolName ?? null,
          toolLabel: toolMeta?.label ?? null,
          toolEmoji: toolMeta?.emoji ?? null,
          sessionTitle: matchingSqlite?.title ?? null,
          gitBranch: matchingSqlite?.gitBranch ?? null,
          inputTokens: matchingSqlite?.inputTokens ?? null,
          outputTokens: matchingSqlite?.outputTokens ?? null,
          activeSessionCount: Math.max(1, sqliteSessions.length),
          startedAtMs: this.applyAnchor(
            live.startedAtMs ?? matchingSqlite?.startedAtMs ?? null,
            live.pid ?? null,
            nowMs,
          ),
          lastActivityAtMs: live.updatedAtMs,
          isLive: true,
          effort: matchingSqlite?.effort ?? this.effortLevel(),
        };
        const remembered = this.rememberActivity(
          kind,
          snapshot.toolLabel,
          snapshot.toolEmoji,
          snapshot.model,
          snapshot.provider,
        );
        return applyPrivacy({ ...snapshot, lastActivity: remembered }, this.config);
      }
    }

    if (matchingSqlite) {
      const kind = inferKindFromSqlite(matchingSqlite, nowMs);
      const toolMeta = matchingSqlite.latestToolName
        ? classifyTool(matchingSqlite.latestToolName)
        : null;

      const snapshot: ActivitySnapshot = {
        kind,
        profileName: matchingSqlite.profileName,
        platform: matchingSqlite.source,
        model: matchingSqlite.model,
        provider: matchingSqlite.provider,
        toolName: matchingSqlite.latestToolName,
        toolLabel: toolMeta?.label ?? null,
        toolEmoji: toolMeta?.emoji ?? null,
        sessionTitle: matchingSqlite.title,
        gitBranch: matchingSqlite.gitBranch,
        inputTokens: matchingSqlite.inputTokens,
        outputTokens: matchingSqlite.outputTokens,
        activeSessionCount: sqliteSessions.length,
        startedAtMs: this.resolveSteadyStartMs(null, nowMs),
        lastActivityAtMs: matchingSqlite.lastActivityAtMs,
        isLive: false,
        effort: matchingSqlite.effort ?? this.effortLevel(),
      };
      const remembered = this.rememberActivity(
        kind,
        snapshot.toolLabel,
        snapshot.toolEmoji,
        snapshot.model,
        snapshot.provider,
      );
      return applyPrivacy({ ...snapshot, lastActivity: remembered }, this.config);
    }

    return applyPrivacy(
      {
        kind: 'idle',
        profileName: 'default',
        platform: null,
        model: null,
        provider: null,
        toolName: null,
        toolLabel: null,
        toolEmoji: '💤',
        sessionTitle: null,
        gitBranch: null,
        inputTokens: null,
        outputTokens: null,
        activeSessionCount: 0,
        startedAtMs: this.resolveSteadyStartMs(null, nowMs),
        lastActivityAtMs: null,
        isLive: false,
        lastActivity: this.lastActivity,
      },
      this.config,
    );
  }
}
