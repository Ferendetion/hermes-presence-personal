import { describe, expect, it } from 'vitest';
import { loadConfig } from '../src/config.js';
import { mapSnapshotToPresence } from '../src/discord/presence-mapper.js';
import type { ActivitySnapshot } from '../src/types.js';

function baseSnapshot(overrides: Partial<ActivitySnapshot> = {}): ActivitySnapshot {
  return {
    kind: 'terminal',
    dataSource: 'live-plugin',
    profileName: 'default',
    platform: 'cli',
    model: 'gpt-5',
    provider: 'openai',
    toolName: 'terminal',
    toolLabel: 'Running terminal command',
    toolEmoji: '💻',
    sessionTitle: null,
    gitBranch: null,
    inputTokens: null,
    outputTokens: null,
    activeSessionCount: 1,
    startedAtMs: 1_750_000_000_000,
    lastActivityAtMs: 1_750_000_010_000,
    isLive: true,
    ...overrides,
  };
}

describe('presence-mapper', () => {
  it('shows the reasoning effort instead of a live badge', () => {
    const config = loadConfig(['--dry-run'], { PRIVACY_HIDE_MODEL: 'false' });
    const payload = mapSnapshotToPresence(baseSnapshot({ effort: 'medium' }), config);
    expect(payload.state).toContain('med');
    expect(payload.state).not.toContain('effort');
    expect(payload.state).not.toContain('live');
  });

  it('drops the effort token when RPC_SHOW_EFFORT is false', () => {
    const config = loadConfig(['--dry-run'], { RPC_SHOW_EFFORT: 'false' });
    const payload = mapSnapshotToPresence(baseSnapshot({ effort: 'high' }), config);
    expect(payload.state).not.toContain('high');
  });

  it('formats active presence with model and live badge', () => {
    const config = loadConfig(['--dry-run'], {
      PRIVACY_HIDE_MODEL: 'false',
    });
    const payload = mapSnapshotToPresence(baseSnapshot(), config);
    expect(payload.details).toContain('Running terminal command');
    expect(payload.state).toContain('gpt-5');
    expect(payload.state).not.toContain('live');
    expect(payload.startTimestamp).toBe(1_750_000_000_000);
  });

  it('uses one single global timer for idle and every activity', () => {
    const config = loadConfig(['--dry-run'], {});
    const kinds = [
      'thinking',
      'terminal',
      'reading',
      'writing',
      'browser',
      'tool',
      'completed',
      'error',
      'idle',
    ] as const;
    const stamps = kinds.map(
      (kind) => mapSnapshotToPresence(baseSnapshot({ kind }), config).startTimestamp,
    );
    expect(new Set(stamps).size).toBe(1);
    expect(stamps[0]).toBe(1_750_000_000_000);
  });

  it('shows only the model while idle (no last-task line)', () => {
    const config = loadConfig(['--dry-run'], {});
    const payload = mapSnapshotToPresence(
      baseSnapshot({
        kind: 'idle',
        model: null,
        provider: null,
        toolName: null,
        toolLabel: null,
        toolEmoji: '💤',
        lastActivity: {
          kind: 'reading',
          toolLabel: 'Reading files',
          toolEmoji: '📖',
          atMs: 1_750_000_000_000,
          model: 'tokenharbor/deepseek-v4.1-flash:free',
          provider: 'custom:local-(localhost:20128)',
        },
      }),
      config,
    );
    expect(payload.details).toBe(config.display.idleText);
    expect(payload.state).toBe('deepseek-v4.1-flash');
    expect(payload.state).not.toContain('Last');
  });

  it('falls back to the app name while idle without a known model', () => {
    const config = loadConfig(['--dry-run'], {});
    const payload = mapSnapshotToPresence(
      baseSnapshot({ kind: 'idle', model: null, provider: null, lastActivity: null }),
      config,
    );
    expect(payload.state).toBe('Hermes Agent');
  });

  it('shows the last used AI model on the small icon while idle', () => {
    const config = loadConfig(['--dry-run'], {});
    const payload = mapSnapshotToPresence(
      baseSnapshot({
        kind: 'idle',
        model: null,
        provider: null,
        toolName: null,
        toolLabel: null,
        toolEmoji: '💤',
        lastActivity: {
          kind: 'terminal',
          toolLabel: 'Running terminal command',
          toolEmoji: '💻',
          atMs: 1_750_000_000_000,
          model: 'tokenharbor/deepseek-v4.1-flash:free',
          provider: 'custom:local-(localhost:20128)',
        },
      }),
      config,
    );
    expect(payload.smallImageKey).toContain('deepseek-color.png');
    expect(payload.smallImageText).toBe('tokenharbor/deepseek-v4.1-flash:free');
  });

  it('hides the idle model icon when the model must stay private', () => {
    const config = loadConfig(['--dry-run'], { PRIVACY_HIDE_MODEL: 'true' });
    const payload = mapSnapshotToPresence(
      baseSnapshot({
        kind: 'idle',
        model: null,
        provider: null,
        lastActivity: {
          kind: 'terminal',
          toolLabel: 'Running terminal command',
          toolEmoji: '💻',
          atMs: 1_750_000_000_000,
          model: 'gpt-5',
          provider: 'openai',
        },
      }),
      config,
    );
    expect(payload.smallImageKey).toBeUndefined();
  });

  it('truncates fields exceeding 128 characters', () => {
    const config = loadConfig(['--dry-run'], {
      PRIVACY_HIDE_SESSION_TITLE: 'false',
    });
    const payload = mapSnapshotToPresence(
      baseSnapshot({ sessionTitle: 'A'.repeat(200) }),
      config,
    );
    expect(payload.details.length).toBeLessThanOrEqual(128);
  });

  it('includes repo button only when PRIVACY_HIDE_REPO=false and URL is set', () => {
    const hiddenConfig = loadConfig(['--dry-run'], {
      PRIVACY_HIDE_REPO: 'true',
      RPC_REPO_URL: 'https://github.com/example/repo',
    });
    expect(mapSnapshotToPresence(baseSnapshot(), hiddenConfig).buttons).toBeUndefined();

    const shownConfig = loadConfig(['--dry-run'], {
      PRIVACY_HIDE_REPO: 'false',
      RPC_REPO_URL: 'https://github.com/example/repo',
    });
    expect(mapSnapshotToPresence(baseSnapshot(), shownConfig).buttons).toEqual([
      { label: 'View Project', url: 'https://github.com/example/repo' },
    ]);
  });
});
