import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

const tempDirs: string[] = [];

// Pick any available interpreter, and skip the suite when Python is absent (CI runners vary).
const PYTHON = ['python', 'python3'].find(
  (cmd) => spawnSync(cmd, ['--version'], { stdio: 'ignore' }).status === 0,
);
const describePython = PYTHON ? describe : describe.skip;
const PY_TIMEOUT_MS = 30_000;

function makeTempDir(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'hermes-rpc-py-'));
  tempDirs.push(dir);
  return dir;
}

afterEach(() => {
  while (tempDirs.length > 0) {
    fs.rmSync(tempDirs.pop()!, { recursive: true, force: true });
  }
});

describePython('Python Hermes integrations', () => {
  it('Hermes plugin emits sanitized JSON and redacts prompts/args', () => {
    const hermesHome = makeTempDir();
    const pluginPath = path.resolve(process.cwd(), 'integrations', 'hermes-plugin', '__init__.py');

    const script = `
import importlib.util, json, os
spec = importlib.util.spec_from_file_location("hermes_presence_plugin", r"${pluginPath}")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)

hooks = {}
class Ctx:
    def register_hook(self, name, fn):
        hooks[name] = fn

mod.register(Ctx())
hooks["on_session_start"](session_id="s1", platform="cli", model="gpt-5")
hooks["pre_tool_call"](session_id="s1", tool_name="terminal", args={"command": "SECRET_TOKEN_123"})
`;
    execFileSync(PYTHON!, ['-c', script], {
      env: { ...process.env, HERMES_HOME: hermesHome },
      timeout: PY_TIMEOUT_MS,
    });

    const outPath = path.join(hermesHome, 'presence', 'live-state.json');
    const raw = fs.readFileSync(outPath, 'utf8');
    expect(raw).not.toContain('SECRET_TOKEN_123');
    const parsed = JSON.parse(raw);
    expect(parsed.source).toBe('plugin');
    expect(parsed.activity).toBe('tool');
    expect(parsed.toolName).toBe('terminal');
    expect(parsed.model).toBe('gpt-5');
  }, PY_TIMEOUT_MS);

  it('Gateway hook emits sanitized JSON and redacts messages/responses', () => {
    const hermesHome = makeTempDir();
    const hookPath = path.resolve(process.cwd(), 'integrations', 'gateway-hook', 'handler.py');

    const script = `
import importlib.util
spec = importlib.util.spec_from_file_location("hermes_presence_gw", r"${hookPath}")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)

mod.handle("agent:step", {
    "session_id": "gw-1",
    "platform": "telegram",
    "model": "claude-4",
    "provider": "anthropic",
    "tool_names": ["read_file"],
    "message": "PRIVATE_USER_PROMPT",
    "response": "PRIVATE_ASSISTANT_RESPONSE",
})
`;
    execFileSync(PYTHON!, ['-c', script], {
      env: { ...process.env, HERMES_HOME: hermesHome },
      timeout: PY_TIMEOUT_MS,
    });

    const outPath = path.join(hermesHome, 'presence', 'live-state.json');
    const raw = fs.readFileSync(outPath, 'utf8');
    expect(raw).not.toContain('PRIVATE_USER_PROMPT');
    expect(raw).not.toContain('PRIVATE_ASSISTANT_RESPONSE');
    const parsed = JSON.parse(raw);
    expect(parsed.source).toBe('gateway-hook');
    expect(parsed.activity).toBe('tool');
    expect(parsed.toolName).toBe('read_file');
  }, PY_TIMEOUT_MS);
});
