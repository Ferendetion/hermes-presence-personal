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
  it('formats active presence with model and live badge', () => {
    const config = loadConfig(['--dry-run'], {
      PRIVACY_HIDE_MODEL: 'false',
    });
    const payload = mapSnapshotToPresence(baseSnapshot(), config);
    expect(payload.details).toContain('Running terminal command');
    expect(payload.state).toContain('openai/gpt-5');
    expect(payload.state).toContain('live');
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

  it('shows the last completed activity under the idle text', () => {
    const config = loadConfig(['--dry-run'], {});
    const payload = mapSnapshotToPresence(
      baseSnapshot({
        kind: 'idle',
        toolName: null,
        toolLabel: null,
        toolEmoji: '💤',
        lastActivity: {
          kind: 'reading',
          toolLabel: 'Reading files',
          toolEmoji: '📖',
          atMs: 1_750_000_000_000,
        },
      }),
      config,
    );
    expect(payload.details).toBe(config.display.idleText);
    expect(payload.state).toBe('Last: 📖 Reading files');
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
