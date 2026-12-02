import { formatModelLabel } from './model-label.js';
import { resolveModelAsset } from './model-assets.js';
import type { ActivitySnapshot, AppConfig, DiscordPresencePayload } from '../types.js';

const DISCORD_FIELD_MAX = 128;

function truncateField(value: string, max: number = DISCORD_FIELD_MAX): string {
  if (value.length <= max) return value;
  return `${value.slice(0, max - 1)}…`;
}

function describeActivity(
  kind: ActivityKindLike,
  toolLabel: string | null | undefined,
  toolEmoji: string | null | undefined,
): string | null {
  switch (kind) {
    case 'thinking':
      return '🧠 Thinking';
    case 'completed':
      return '✅ Task completed';
    case 'error':
      return '⚠️ Encountered an error';
    case 'idle':
      return null;
    default:
      if (toolLabel) {
        return `${toolEmoji ?? '🛠️'} ${toolLabel}`;
      }
      return null;
  }
}

type ActivityKindLike = ActivitySnapshot['kind'];

/**
 * Mobile clients truncate the state line hard, so the label is shortened:
 * leading vendor namespaces are dropped and the whole string is capped.
 */
function compactModelLabel(label: string | null, max = 20): string | null {
  if (!label) return null;
  let out = label.trim();
  // tokenharbor/deepseek-v4.1-flash:free -> deepseek-v4.1-flash:free
  const slash = out.lastIndexOf('/');
  if (slash > 0) {
    out = out.slice(slash + 1);
  }
  // drop pricing tags such as :free / :beta — they add width and no meaning
  out = out.replace(/:(free|beta|preview|latest)$/i, '');
  if (out.length > max) {
    out = `${out.slice(0, max - 1)}…`;
  }
  return out;
}


function formatActivityHeading(snapshot: ActivitySnapshot): string {
  const described = describeActivity(snapshot.kind, snapshot.toolLabel, snapshot.toolEmoji);
  if (described) return described;
  return '💤 Idle';
}

/** `high` / `medium` / `max` — short enough to survive mobile truncation. */
function compactEffort(effort: string): string {
  const normalized = effort.trim().toLowerCase();
  const map: Record<string, string> = {
    minimal: 'min',
    minimum: 'min',
    medium: 'med',
    maximum: 'max',
    thinking: 'think',
  };
  return map[normalized] ?? normalized.slice(0, 5);
}

export function mapSnapshotToPresence(
  snapshot: ActivitySnapshot,
  config: AppConfig,
): DiscordPresencePayload {
  const { display, privacy } = config;
  const heading = formatActivityHeading(snapshot);

  const detailParts: string[] = [heading];
  if (snapshot.kind !== 'idle' && snapshot.sessionTitle && !privacy.hideSessionTitle) {
    detailParts.push(snapshot.sessionTitle);
  } else if (snapshot.kind !== 'idle' && snapshot.activeSessionCount > 1 && !privacy.stealthMode) {
    detailParts.push(`${snapshot.activeSessionCount} active tasks`);
  }

  const details = truncateField(
    snapshot.kind === 'idle' ? display.idleText : detailParts.join(' · '),
  );

  const idleModel = snapshot.kind === 'idle' ? snapshot.lastActivity?.model ?? null : null;
  const idleProvider = snapshot.kind === 'idle' ? snapshot.lastActivity?.provider ?? null : null;

  const stateParts: string[] = [];
  if (snapshot.kind !== 'idle') {
    if (snapshot.model && !privacy.hideModel && !privacy.stealthMode) {
      const modelLabel = compactModelLabel(
        formatModelLabel(snapshot.model, snapshot.provider),
      );
      if (modelLabel) {
        stateParts.push(modelLabel);
      }
    }
    if (snapshot.profileName && snapshot.profileName !== 'default' && !privacy.stealthMode) {
      stateParts.push(`profile:${snapshot.profileName}`);
    }
    if (snapshot.gitBranch && !privacy.hideGitBranch && !privacy.stealthMode) {
      stateParts.push(`branch:${snapshot.gitBranch}`);
    }
    if (
      snapshot.inputTokens !== null &&
      snapshot.outputTokens !== null &&
      !privacy.hideTokens &&
      !privacy.stealthMode
    ) {
      const total = snapshot.inputTokens + snapshot.outputTokens;
      if (total > 0) {
        stateParts.push(`${total.toLocaleString('en-US')} tok`);
      }
    }
    if (display.showEffort && snapshot.effort && !privacy.stealthMode) {
      stateParts.push(compactEffort(snapshot.effort));
    }
  }

  const idleModelLabel =
    snapshot.kind === 'idle' && !privacy.hideModel && !privacy.stealthMode
      ? compactModelLabel(formatModelLabel(idleModel, idleProvider))
      : null;

  const state = truncateField(
    stateParts.length > 0
      ? stateParts.join(' · ')
      : idleModelLabel
        ? idleModelLabel
        : snapshot.kind === 'idle'
          ? 'Hermes Agent'
          : 'Hermes Agent active',
  );

  const payload: DiscordPresencePayload = {
    details,
    state,
  };

  if (display.showElapsedTime && snapshot.startedAtMs) {
    // One single global timer: identical for every activity (including idle),
    // stamped once when Hermes started. No per-activity timers.
    payload.startTimestamp = snapshot.startedAtMs;
  }

  if (display.largeImageKey) {
    payload.largeImageKey = display.largeImageKey;
    if (display.largeImageText) {
      payload.largeImageText = truncateField(display.largeImageText);
    }
  }

  // Small icon: the AI model. While idle, replay the model of the last activity.
  const effectiveModel =
    snapshot.kind === 'idle' ? (snapshot.lastActivity?.model ?? null) : snapshot.model;
  const effectiveProvider =
    snapshot.kind === 'idle' ? (snapshot.lastActivity?.provider ?? null) : snapshot.provider;

  if (
    display.modelIconsEnabled &&
    !privacy.hideModel &&
    !privacy.stealthMode &&
    (effectiveModel || effectiveProvider)
  ) {
    const modelAsset = resolveModelAsset(
      effectiveModel,
      effectiveProvider,
      display.smallImageKey || 'hermes-active',
      display.modelAssetMap,
    );
    payload.smallImageKey = modelAsset.key;
    payload.smallImageText = truncateField(
      formatModelLabel(effectiveModel, effectiveProvider) ?? modelAsset.label,
    );
  } else if (display.smallImageKey && snapshot.kind !== 'idle') {
    payload.smallImageKey = display.smallImageKey;
    payload.smallImageText = truncateField(
      snapshot.isLive ? 'Live hook connected' : 'SQLite monitor',
    );
  }

  if (!privacy.hideRepo && !privacy.stealthMode && display.repoUrl) {
    payload.buttons = [
      {
        label: truncateField(display.repoButtonLabel, 32),
        url: display.repoUrl,
      },
    ];
  }

  return payload;
}
