import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { isPaused, pauseFile, setPaused } from '../src/state/pause.js';

const dirs: string[] = [];

function makePresenceFile(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'hermes-pause-'));
  dirs.push(dir);
  return path.join(dir, 'live-state.json');
}

afterEach(() => {
  while (dirs.length > 0) {
    fs.rmSync(dirs.pop()!, { recursive: true, force: true });
  }
});

describe('pause flag', () => {
  it('is inactive by default', () => {
    const presenceFile = makePresenceFile();
    expect(isPaused(presenceFile)).toBe(false);
    expect(fs.existsSync(pauseFile(presenceFile))).toBe(false);
  });

  it('writes and removes the flag', () => {
    const presenceFile = makePresenceFile();
    setPaused(presenceFile, true);
    expect(isPaused(presenceFile)).toBe(true);

    setPaused(presenceFile, false);
    expect(isPaused(presenceFile)).toBe(false);
  });

  it('tolerates resuming twice', () => {
    const presenceFile = makePresenceFile();
    expect(() => setPaused(presenceFile, false)).not.toThrow();
  });
});