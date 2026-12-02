import fs from 'node:fs';
import path from 'node:path';

/** Presence can be paused without stopping the companion, so resuming is instant. */
export function pauseFile(presenceFile: string): string {
  return path.join(path.dirname(presenceFile), 'paused');
}

export function isPaused(presenceFile: string): boolean {
  try {
    return fs.existsSync(pauseFile(presenceFile));
  } catch {
    return false;
  }
}

export function setPaused(presenceFile: string, paused: boolean): void {
  const file = pauseFile(presenceFile);
  if (paused) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, new Date().toISOString(), 'utf8');
    return;
  }
  try {
    fs.unlinkSync(file);
  } catch {
    // Already resumed
  }
}