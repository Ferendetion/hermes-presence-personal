import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { afterEach, describe, expect, it } from 'vitest';
import { scanAllProfileDatabases } from '../src/hermes/sqlite-monitor.js';

const tempDirs: string[] = [];

function makeTempHermesHome(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'hermes-rpc-sqlite-'));
  tempDirs.push(dir);
  return dir;
}

function createFullDb(dbPath: string): DatabaseSync {
  fs.mkdirSync(path.dirname(dbPath), { recursive: true });
  const db = new DatabaseSync(dbPath);
  db.exec(`
    CREATE TABLE sessions (
      id TEXT PRIMARY KEY,
      source TEXT NOT NULL,
      model TEXT,
      billing_provider TEXT,
      profile_name TEXT,
      title TEXT,
      git_branch TEXT,
      started_at REAL NOT NULL,
      ended_at REAL,
      last_activity_at REAL,
      last_activity_description TEXT,
      tool_call_count INTEGER DEFAULT 0,
      input_tokens INTEGER DEFAULT 0,
      output_tokens INTEGER DEFAULT 0
    );
    CREATE TABLE messages (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      session_id TEXT NOT NULL,
      role TEXT NOT NULL,
      tool_name TEXT,
      timestamp REAL NOT NULL
    );
  `);
  return db;
}

afterEach(() => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop()!;
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

describe('sqlite-monitor', () => {
  it('returns empty array when database is missing', () => {
    const home = makeTempHermesHome();
    const sessions = scanAllProfileDatabases(home, [], [], 1800, Date.now());
    expect(sessions).toEqual([]);
  });

  it('reads active sessions across multiple profiles and filters stale/excluded ones', () => {
    const home = makeTempHermesHome();
    const nowSec = 1_750_000_000;
    const nowMs = nowSec * 1000;

    // Default profile DB: 1 active + 1 stale
    const defaultDb = createFullDb(path.join(home, 'state.db'));
    defaultDb
      .prepare(
        `INSERT INTO sessions (id, source, model, billing_provider, profile_name, title, git_branch, started_at, last_activity_at, tool_call_count, input_tokens, output_tokens)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      )
      .run('s-active', 'cli', 'gpt-5', 'openai', 'default', 'Secret Task', 'main', nowSec - 120, nowSec - 5, 4, 100, 50);
    defaultDb
      .prepare(
        `INSERT INTO sessions (id, source, model, billing_provider, profile_name, started_at, last_activity_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)`,
      )
      .run('s-stale', 'cli', 'gpt-5', 'openai', 'default', nowSec - 5000, nowSec - 3600);
    defaultDb
      .prepare(`INSERT INTO messages (session_id, role, tool_name, timestamp) VALUES (?, ?, ?, ?)`)
      .run('s-active', 'tool', 'terminal', nowSec - 5);
    defaultDb.close();

    // Coding profile DB: newer active session
    const codingDb = createFullDb(path.join(home, 'profiles', 'coding', 'state.db'));
    codingDb
      .prepare(
        `INSERT INTO sessions (id, source, model, billing_provider, profile_name, started_at, last_activity_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)`,
      )
      .run('s-coding', 'desktop', 'claude-4', 'anthropic', 'coding', nowSec - 60, nowSec - 1);
    codingDb.close();

    // Excluded profile DB
    const noisyDb = createFullDb(path.join(home, 'profiles', 'routing-agent', 'state.db'));
    noisyDb
      .prepare(
        `INSERT INTO sessions (id, source, model, billing_provider, profile_name, started_at, last_activity_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)`,
      )
      .run('s-noisy', 'gateway', 'mini', 'openai', 'routing-agent', nowSec - 10, nowSec);
    noisyDb.close();

    const sessions = scanAllProfileDatabases(home, [], ['routing-agent'], 1800, nowMs);
    expect(sessions.map((s) => s.id)).toEqual(['s-coding', 's-active']);
    expect(sessions[1].latestToolName).toBe('terminal');
    expect(sessions[1].inputTokens).toBe(100);
  });

  it('reads the per-session reasoning effort from model_config', () => {
    const home = makeTempHermesHome();
    const nowSec = 1_750_000_000;
    const dbPath = path.join(home, 'state.db');
    const db = new DatabaseSync(dbPath);
    db.exec(`CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at REAL NOT NULL, model_config TEXT);`);
    db.prepare(`INSERT INTO sessions (id, started_at, model_config) VALUES (?, ?, ?)`).run(
      's-effort',
      nowSec - 5,
      JSON.stringify({ model: 'deepseek-v4.1', reasoning_config: { enabled: true, effort: 'high' } }),
    );
    db.close();

    const sessions = scanAllProfileDatabases(home, [], [], 1800, nowSec * 1000);
    expect(sessions[0].effort).toBe('high');
  });

  it('handles minimal schema without optional columns', () => {
    const home = makeTempHermesHome();
    const nowSec = 1_750_000_000;
    const dbPath = path.join(home, 'state.db');
    const db = new DatabaseSync(dbPath);
    db.exec(`CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at REAL NOT NULL);`);
    db.prepare(`INSERT INTO sessions (id, started_at) VALUES (?, ?)`).run('s-min', nowSec - 10);
    db.close();

    const sessions = scanAllProfileDatabases(home, [], [], 1800, nowSec * 1000);
    expect(sessions).toHaveLength(1);
    expect(sessions[0].id).toBe('s-min');
    expect(sessions[0].profileName).toBe('default');
  });
});
