import { describe, expect, it } from 'vitest';
import { formatModelLabel, isGenericProvider } from '../src/discord/model-label.js';

describe('model-label', () => {
  it('drops local/custom provider prefixes and keeps the model identifier', () => {
    expect(
      formatModelLabel(
        'tokenharbor/deepseek-v4.1-flash:free',
        'custom:local-(localhost:20128)',
      ),
    ).toBe('tokenharbor/deepseek-v4.1-flash:free');

    expect(formatModelLabel('deepseek-v4.1-flash:free', 'custom')).toBe('deepseek-v4.1-flash:free');
    expect(formatModelLabel('qwen3-coder', 'local')).toBe('qwen3-coder');
    expect(formatModelLabel('mistral-small', 'http://127.0.0.1:8080/v1')).toBe('mistral-small');
  });

  it('keeps namespaced models exactly as the client shows them', () => {
    expect(formatModelLabel('ag/gemini-4-hydrogen', 'antigravity')).toBe('ag/gemini-4-hydrogen');
    expect(formatModelLabel('openai/gpt-5', 'openai')).toBe('openai/gpt-5');
  });

  it('still shows a meaningful provider when the model has no namespace', () => {
    expect(formatModelLabel('gpt-5', 'openai')).toBe('openai/gpt-5');
    expect(formatModelLabel('claude-4', 'anthropic')).toBe('anthropic/claude-4');
  });

  it('never duplicates the provider inside the label', () => {
    expect(formatModelLabel('openai/gpt-5', 'openai')).toBe('openai/gpt-5');
    expect(formatModelLabel('gpt-5', 'gpt-5')).toBe('gpt-5');
  });

  it('falls back sensibly when the model is missing', () => {
    expect(formatModelLabel(null, 'openai')).toBe('openai');
    expect(formatModelLabel(null, null)).toBeNull();
    expect(formatModelLabel('', '')).toBeNull();
  });

  it('detects generic providers', () => {
    expect(isGenericProvider('custom:local-(localhost:20128)')).toBe(true);
    expect(isGenericProvider('Custom')).toBe(true);
    expect(isGenericProvider('openai-compatible')).toBe(true);
    expect(isGenericProvider('unknown')).toBe(true);
    expect(isGenericProvider('openai')).toBe(false);
    expect(isGenericProvider('antigravity')).toBe(false);
    expect(isGenericProvider(null)).toBe(false);
  });

  it('catches every local host form, not just localhost', () => {
    const localProviders = [
      'custom',
      'custom:local-(localhost:20128)',
      'local',
      'local-server',
      'localhost',
      'localhost:8080',
      'http://127.0.0.1:1234/v1',
      'http://[::1]:11434',
      '0.0.0.0:8000',
      'proxy-(192.168.1.9:8080)',
      'llm-box.local',
      'ollama',
      'lmstudio',
      'vllm',
      'llama.cpp',
      'text-generation-webui',
      'jan',
      'koboldcpp',
    ];
    for (const provider of localProviders) {
      expect(isGenericProvider(provider), provider).toBe(true);
      expect(formatModelLabel('some-model', provider), provider).toBe('some-model');
    }
  });

  it('keeps real remote providers untouched', () => {
    for (const provider of ['openai', 'anthropic', 'antigravity', 'openrouter', 'xai', 'google']) {
      expect(isGenericProvider(provider), provider).toBe(false);
    }
    expect(formatModelLabel('sonnet-4', 'anthropic')).toBe('anthropic/sonnet-4');
  });
});