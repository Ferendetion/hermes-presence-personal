import { describe, expect, it } from 'vitest';
import { classifyTool } from '../src/hermes/tool-classifier.js';

describe('tool-classifier', () => {
  it('classifies known Hermes tools accurately', () => {
    expect(classifyTool('terminal').kind).toBe('terminal');
    expect(classifyTool('read_file').kind).toBe('reading');
    expect(classifyTool('write_file').kind).toBe('writing');
    expect(classifyTool('patch').kind).toBe('writing');
    expect(classifyTool('browser_exec').kind).toBe('browser');
  });

  it('classifies MCP tools with server name', () => {
    const res = classifyTool('mcp__github__create_issue');
    expect(res.kind).toBe('tool');
    expect(res.label).toContain('github');
    expect(res.emoji).toBe('🔌');
  });

  it('handles unknown or empty tool names safely', () => {
    expect(classifyTool(null).kind).toBe('tool');
    expect(classifyTool('custom_analyzer').label).toContain('custom_analyzer');
  });
});
