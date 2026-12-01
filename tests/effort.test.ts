import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readEffort } from '../src/hermes/effort.js';

const tempDirs: string[] = [];

function makeHome(config: string): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'hermes-effort-'));
  tempDirs.push(dir);
  fs.writeFileSync(path.join(dir, 'config.yaml'), config, 'utf8');
  return dir;
}

afterEach(() => {
  while (tempDirs.length > 0) {
    fs.rmSync(tempDirs.pop()!, { recursive: true, force: true });
  }
});

describe('readEffort', () => {
  it('reads agent.reasoning_effort from config.yaml', () => {
    const home = makeHome(`_config_version: 50\nagent:\n  max_turns: 500\n  reasoning_effort: medium\n  verbose: false\n`);
    expect(readEffort(home, {}).level).toBe('medium');
  });

  it('supports quoted and uppercase values', () => {
    const home = makeHome(`agent:\n  reasoning_effort: "HIGH"\n`);
    expect(readEffort(home, {}).level).toBe('high');
  });

  it('supports the dict form', () => {
    const home = makeHome(`agent:\n  reasoning_effort:\n    effort: thinking\n`);
    expect(readEffort(home, {}).level).toBe('thinking');
  });

  it('ignores reasoning_effort outside the agent block', () => {
    const home = makeHome(`other:\n  reasoning_effort: low\nagent:\n  max_turns: 10\n`);
    expect(readEffort(home, {}).level).toBeNull();
  });

  it('prefers HERMES_REASONING_EFFORT env over config', () => {
    const home = makeHome(`agent:\n  reasoning_effort: low\n`);
    const info = readEffort(home, { HERMES_REASONING_EFFORT: 'max' });
    expect(info).toEqual({ level: 'max', source: 'env' });
  });

  it('returns null when nothing is configured', () => {
    const home = fs.mkdtempSync(path.join(os.tmpdir(), 'hermes-effort-empty-'));
    tempDirs.push(home);
    expect(readEffort(home, {}).level).toBeNull();
  });
});