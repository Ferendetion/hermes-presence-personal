import fs from 'node:fs';
import path from 'node:path';

export interface EffortInfo {
  /** Normalized level, e.g. `medium`, `high`, `thinking`. */
  level: string | null;
  /** Where the value came from, useful for debug logs. */
  source: 'env' | 'config' | 'none';
}

const LEVEL_ALIASES: Record<string, string> = {
  none: 'none',
  minimal: 'minimal',
  min: 'minimal',
  low: 'low',
  medium: 'medium',
  med: 'medium',
  high: 'high',
  max: 'max',
  maximum: 'max',
  thinking: 'thinking',
  think: 'thinking',
};

function normalize(value: string): string | null {
  const cleaned = value.trim().replace(/^["']|["']$/g, '').toLowerCase();
  if (cleaned === '') return null;
  return LEVEL_ALIASES[cleaned] ?? cleaned;
}

/**
 * Reads the reasoning effort Hermes is configured with.
 *
 * Resolution order: `HERMES_REASONING_EFFORT` env → `agent.reasoning_effort` in
 * `<hermes home>/config.yaml` (string or `{effort: ...}` dict form).
 */
export function readEffort(hermesHome: string, env: NodeJS.ProcessEnv = process.env): EffortInfo {
  const fromEnv = normalize(env.HERMES_REASONING_EFFORT ?? '');
  if (fromEnv) {
    return { level: fromEnv, source: 'env' };
  }

  const candidates = [
    path.join(hermesHome, 'config.yaml'),
    path.join(hermesHome, 'cli-config.yaml'),
  ];

  for (const file of candidates) {
    const level = readEffortFromConfig(file);
    if (level) {
      return { level, source: 'config' };
    }
  }

  return { level: null, source: 'none' };
}

function readEffortFromConfig(file: string): string | null {
  let text: string;
  try {
    if (!fs.existsSync(file)) return null;
    text = fs.readFileSync(file, 'utf8');
  } catch {
    return null;
  }

  const lines = text.split(/\r?\n/);
  let inAgent = false;
  let agentIndent = 0;

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    if (!line.trim() || line.trimStart().startsWith('#')) continue;
    const indent = line.length - line.trimStart().length;

    if (!inAgent) {
      if (/^agent:\s*$/.test(line.trimEnd())) {
        inAgent = true;
        agentIndent = indent;
      }
      continue;
    }

    // Left the agent block
    if (indent <= agentIndent) break;

    const match = line.trim().match(/^reasoning_effort:\s*(.*)$/);
    if (!match) continue;

    const inline = match[1].trim();
    if (inline !== '') {
      const direct = normalize(inline);
      if (direct) return direct;
      continue;
    }

    // Dict form: reasoning_effort:\n  effort: thinking
    const parentIndent = indent;
    for (let j = i + 1; j < lines.length; j += 1) {
      const child = lines[j];
      if (!child.trim() || child.trimStart().startsWith('#')) continue;
      const childIndent = child.length - child.trimStart().length;
      if (childIndent <= parentIndent) break;
      const dictMatch = child.trim().match(/^(?:effort|level):\s*(.+)$/);
      if (dictMatch) {
        const nested = normalize(dictMatch[1]);
        if (nested) return nested;
      }
    }
  }

  return null;
}