export type ActivityKind =
  | 'thinking'
  | 'terminal'
  | 'reading'
  | 'writing'
  | 'browser'
  | 'tool'
  | 'idle'
  | 'completed'
  | 'error';

export type LogLevel = 'debug' | 'info' | 'warn' | 'error';

export interface PrivacyConfig {
  stealthMode: boolean;
  hideSessionTitle: boolean;
  hideModel: boolean;
  hideTool: boolean;
  hideGitBranch: boolean;
  hideTokens: boolean;
  hideRepo: boolean;
}

export interface DisplayConfig {
  largeImageKey: string;
  largeImageText: string;
  smallImageKey: string;
  modelIconsEnabled: boolean;
  modelAssetMap: Record<string, string>;
  showEffort: boolean;
  idleText: string;
  showElapsedTime: boolean;
  repoButtonLabel: string;
  repoUrl: string;
}

export interface AppConfig {
  discordClientId: string;
  hermesHome: string;
  presenceFile: string;
  pollIntervalMs: number;
  rpcMinUpdateIntervalMs: number;
  staleSessionSeconds: number;
  liveFeedTtlSeconds: number;
  logLevel: LogLevel;
  includeProfiles: string[];
  excludedProfiles: string[];
  privacy: PrivacyConfig;
  display: DisplayConfig;
  dryRun: boolean;
}

export interface ToolClassification {
  kind: Exclude<ActivityKind, 'thinking' | 'idle' | 'completed' | 'error'>;
  label: string;
  emoji: string;
}

export interface LiveFeedState {
  version: number;
  source: 'plugin' | 'gateway-hook';
  event: string;
  activity: ActivityKind;
  sessionId?: string;
  profileName?: string;
  platform?: string;
  model?: string;
  provider?: string;
  toolName?: string;
  iteration?: number;
  errorCode?: string;
  startedAtMs?: number;
  /** PID of the Hermes process that wrote this feed — used to detect a real restart. */
  pid?: number;
  updatedAtMs: number;
}

export interface SqliteSessionRecord {
  id: string;
  source: string;
  model: string | null;
  provider: string | null;
  profileName: string;
  title: string | null;
  gitBranch: string | null;
  startedAtMs: number;
  endedAtMs: number | null;
  lastActivityAtMs: number;
  lastActivityDescription: string | null;
  toolCallCount: number;
  inputTokens: number;
  outputTokens: number;
  latestToolName: string | null;
  latestRole: string | null;
  /** Per-session reasoning effort (sessions.model_config.reasoning_config.effort). */
  effort: string | null;
}

export interface ActivitySnapshot {
  kind: ActivityKind;
  profileName: string;
  platform: string | null;
  model: string | null;
  provider: string | null;
  toolName: string | null;
  toolLabel: string | null;
  toolEmoji: string | null;
  sessionTitle: string | null;
  gitBranch: string | null;
  inputTokens: number | null;
  outputTokens: number | null;
  activeSessionCount: number;
  startedAtMs: number | null;
  lastActivityAtMs: number | null;
  isLive: boolean;
  /** Reasoning effort configured in Hermes (medium/high/...), shown instead of "live". */
  effort?: string | null;
  /** Last non-idle activity, replayed under the idle text. */
  lastActivity?: LastActivity | null;
}

export interface LastActivity {
  kind: ActivityKind;
  toolLabel: string | null;
  toolEmoji: string | null;
  model?: string | null;
  provider?: string | null;
}

export interface DiscordPresencePayload {
  details: string;
  state: string;
  startTimestamp?: number;
  largeImageKey?: string;
  largeImageText?: string;
  smallImageKey?: string;
  smallImageText?: string;
  buttons?: Array<{ label: string; url: string }>;
}
