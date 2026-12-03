import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { afterEach, describe, expect, it } from 'vitest';
import { loadConfig } from '../src/config.js';
import { ActivityManager } from '../src/state/activity-manager.js';

const tempDirs: string[] = [];

function makeTempEnv(): { home: string; presenceFile: string } {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'hermes-rpc-mgr-'));
  tempDirs.push(home);
  const presenceFile = path.join(home, 'presence', 'live-state.json');
  fs.mkdirSync(path.dirname(presenceFile), { recursive: true });
  return { home, presenceFile };
}

afterEach(() => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop()!;
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

describe('ActivityManager', () => {
  it('returns idle when no live feed or SQLite session exists', () => {
    const { home, presenceFile } = makeTempEnv();
    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    const manager = new ActivityManager(config);
    const snapshot = manager.collect(Date.now());
    expect(snapshot.kind).toBe('idle');
  });

  it('prefers fresh live-feed over SQLite and classifies tools', () => {
    const { home, presenceFile } = makeTempEnv();
    const now = Date.now();
    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'plugin',
        event: 'pre_tool_call',
        activity: 'tool',
        sessionId: 'sess-1',
        profileName: 'default',
        platform: 'cli',
        model: 'gpt-5',
        provider: 'openai',
        toolName: 'write_file',
        startedAtMs: now - 5000,
        updatedAtMs: now - 1000,
      }),
    );

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
      PRIVACY_HIDE_MODEL: 'false',
      PRIVACY_HIDE_TOOL: 'false',
    });
    const manager = new ActivityManager(config);
    const snapshot = manager.collect(now);

    expect(snapshot.kind).toBe('writing');
    expect(snapshot.isLive).toBe(true);
    expect(snapshot.model).toBe('gpt-5');
    expect(snapshot.toolEmoji).toBe('✍️');
  });

  it('redacts sensitive metadata in stealth mode', () => {
    const { home, presenceFile } = makeTempEnv();
    const now = Date.now();
    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'gateway-hook',
        event: 'agent:step',
        activity: 'tool',
        sessionId: 'sess-2',
        profileName: 'coding',
        platform: 'telegram',
        model: 'claude-4',
        provider: 'anthropic',
        toolName: 'terminal',
        startedAtMs: now - 5000,
        updatedAtMs: now - 500,
      }),
    );

    const config = loadConfig(['--dry-run', '--stealth'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    const manager = new ActivityManager(config);
    const snapshot = manager.collect(now);

    expect(snapshot.model).toBeNull();
    expect(snapshot.provider).toBeNull();
    expect(snapshot.toolName).toBeNull();
    expect(snapshot.profileName).toBe('default');
    expect(snapshot.toolLabel).toBe('Working on a task');
  });

  it('keeps startedAtMs constant when switching session or model', () => {
    const { home, presenceFile } = makeTempEnv();
    const t0 = 1_750_000_000_000;

    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'plugin',
        event: 'on_session_start',
        activity: 'thinking',
        sessionId: 'sess-A',
        model: 'gpt-5',
        startedAtMs: t0,
        updatedAtMs: t0,
      }),
    );

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    const manager = new ActivityManager(config);
    const first = manager.collect(t0 + 1000);
    expect(first.startedAtMs).toBe(t0);

    // New session + new model, plugin keeps the same Hermes boot timestamp
    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'plugin',
        event: 'on_session_start',
        activity: 'thinking',
        sessionId: 'sess-B',
        model: 'claude-4',
        startedAtMs: t0,
        updatedAtMs: t0 + 61_000,
      }),
    );

    const second = manager.collect(t0 + 62_000);
    expect(second.model).toBe('claude-4');
    expect(second.startedAtMs).toBe(t0);
  });

  it('keeps the timer across session/agent switches inside the same Hermes process', () => {
    const { home, presenceFile } = makeTempEnv();
    const boot = 1_750_000_000_000;
    const pid = 4242;

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    const manager = new ActivityManager(config);

    const write = (sessionId: string, startedAtMs: number, updatedAtMs: number, pidValue = pid): void => {
      fs.writeFileSync(
        presenceFile,
        JSON.stringify({
          version: 1,
          source: 'plugin',
          event: 'pre_api_request',
          activity: 'thinking',
          sessionId,
          startedAtMs,
          updatedAtMs,
          pid: pidValue,
        }),
      );
    };

    write('s1', boot, boot + 1000);
    expect(manager.collect(boot + 2000).startedAtMs).toBe(boot);

    // Switch session / agent / model: same pid, different stamp -> clock must not move.
    write('s2', boot + 900_000, boot + 900_001);
    expect(manager.collect(boot + 900_002).startedAtMs).toBe(boot);
  });

  it('does not reset when a parallel Hermes process appears', () => {
    const { home, presenceFile } = makeTempEnv();
    const boot = 1_750_000_000_000;
    const livePid = process.pid; // definitely alive => parallel process

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    fs.writeFileSync(
      path.join(home, 'presence-anchor.json'),
      JSON.stringify({ startedAtMs: boot, pid: livePid }),
    );
    fs.renameSync(path.join(home, 'presence-anchor.json'), path.join(path.dirname(presenceFile), 'anchor.json'));

    const manager = new ActivityManager(config);
    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'plugin',
        event: 'pre_api_request',
        activity: 'thinking',
        sessionId: 'gw',
        startedAtMs: boot + 1_200_000,
        updatedAtMs: boot + 1_200_001,
        pid: process.pid,
      }),
    );
    expect(manager.collect(boot + 1_200_002).startedAtMs).toBe(boot);
  });

  it('resets the timer when the Hermes process really restarted', () => {
    const { home, presenceFile } = makeTempEnv();
    const boot = 1_750_000_000_000;
    const deadPid = 0x7ffffff0; // no such process

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    fs.mkdirSync(path.dirname(presenceFile), { recursive: true });
    fs.writeFileSync(
      path.join(path.dirname(presenceFile), 'anchor.json'),
      JSON.stringify({ startedAtMs: boot, pid: deadPid }),
    );

    const manager = new ActivityManager(config);
    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'plugin',
        event: 'on_session_start',
        activity: 'thinking',
        sessionId: 'fresh',
        startedAtMs: boot + 7_200_000,
        updatedAtMs: boot + 7_200_001,
        pid: process.pid,
      }),
    );
    expect(manager.collect(boot + 7_200_002).startedAtMs).toBe(boot + 7_200_000);
  });

  it('keeps the clock but adopts the pid when the anchor predates pid tracking', () => {
    const { home, presenceFile } = makeTempEnv();
    const boot = 1_750_000_000_000;

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    fs.mkdirSync(path.dirname(presenceFile), { recursive: true });
    fs.writeFileSync(path.join(path.dirname(presenceFile), 'anchor.json'), JSON.stringify({ startedAtMs: boot }));

    const manager = new ActivityManager(config);
    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'plugin',
        event: 'pre_api_request',
        activity: 'thinking',
        sessionId: 's',
        startedAtMs: boot + 5_000_000,
        updatedAtMs: boot + 5_000_001,
        pid: process.pid,
      }),
    );
    expect(manager.collect(boot + 5_000_002).startedAtMs).toBe(boot);
  });

  it('persists the SQLite-mode anchor across companion restarts', () => {
    const { home, presenceFile } = makeTempEnv();
    fs.mkdirSync(path.join(home, 'state.db') && path.join(home), { recursive: true });

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });

    const t0 = 1_750_000_000_000;
    const firstManager = new ActivityManager(config);
    // No live feed and no sessions -> anchor falls back to "now"
    firstManager.collect(t0);
    expect(fs.existsSync(path.join(path.dirname(presenceFile), 'anchor.json'))).toBe(true);

    const secondManager = new ActivityManager(config);
    const snapshot = secondManager.collect(t0 + 5_000);
    expect(snapshot.startedAtMs).toBe(t0);
  });

  it('prefers the session effort over the global config value', () => {
    const { home, presenceFile } = makeTempEnv();
    const nowSec = 1_750_000_000;
    const db = new DatabaseSync(path.join(home, 'state.db'));
    db.exec(`CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at REAL NOT NULL, model_config TEXT);`);
    db.prepare(`INSERT INTO sessions (id, started_at, model_config) VALUES (?, ?, ?)`).run(
      'sess-high',
      nowSec - 10,
      JSON.stringify({ reasoning_config: { enabled: true, effort: 'high' } }),
    );
    db.close();
    fs.writeFileSync(
          path.join(home, 'config.yaml'),
          ['agent:', '  reasoning_effort: medium', ''].join('\n'),
        );

    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    const snapshot = new ActivityManager(config).collect(nowSec * 1000);
    expect(snapshot.effort).toBe('high');
  });

  it('remembers the last activity and replays it while idle', () => {
    const { home, presenceFile } = makeTempEnv();
    const config = loadConfig(['--dry-run'], {
      HERMES_HOME: home,
      HERMES_PRESENCE_FILE: presenceFile,
    });
    const manager = new ActivityManager(config);
    const t0 = Date.now();

    fs.writeFileSync(
      presenceFile,
      JSON.stringify({
        version: 1,
        source: 'plugin',
        event: 'pre_tool_call',
        activity: 'tool',
        sessionId: 'sess-1',
        toolName: 'patch',
        startedAtMs: t0 - 5000,
        updatedAtMs: t0 - 1000,
      }),
    );
    const active = manager.collect(t0);
    expect(active.kind).toBe('writing');

    // Live feed expires -> idle, but the last activity must survive
    const idle = manager.collect(t0 + 10 * 60 * 1000);
    expect(idle.kind).toBe('idle');
    expect(idle.lastActivity?.toolLabel).toBe('Editing file');
    expect(idle.lastActivity?.toolEmoji).toBe('🩹');

    // And it must survive a companion restart too
    const restarted = new ActivityManager(config);
    const idleAfterRestart = restarted.collect(t0 + 11 * 60 * 1000);
    expect(idleAfterRestart.lastActivity?.toolLabel).toBe('Editing file');
  });
});
