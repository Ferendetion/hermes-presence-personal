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

  it('omits the elapsed timer while idle', () => {
    const config = loadConfig(['--dry-run'], {});
    const payload = mapSnapshotToPresence(
      baseSnapshot({
        kind: 'idle',
        toolName: null,
        toolLabel: null,
        toolEmoji: '💤',
      }),
      config,
    );
    expect(payload.startTimestamp).toBeUndefined();
  });

  it('includes the elapsed timer for every non-idle activity', () => {
    const config = loadConfig(['--dry-run'], {});
    for (const kind of ['thinking', 'terminal', 'reading', 'writing', 'browser', 'tool', 'completed', 'error'] as const) {
      const payload = mapSnapshotToPresence(baseSnapshot({ kind }), config);
      expect(payload.startTimestamp).toBe(1_750_000_000_000);
    }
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
