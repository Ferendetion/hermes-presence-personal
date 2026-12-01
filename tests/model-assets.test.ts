import { describe, expect, it } from 'vitest';
import { resolveModelAsset } from '../src/discord/model-assets.js';

describe('model-assets', () => {
  it('maps major AI models/providers to dedicated small icon URLs', () => {
    expect(resolveModelAsset('gpt-5', 'openai', 'fallback').key).toContain('openai.png');
    expect(resolveModelAsset('claude-4-sonnet', 'anthropic', 'fallback').key).toContain('claude-color.png');
    expect(resolveModelAsset('gemini-2.5-pro', 'google', 'fallback').key).toContain('gemini-color.png');
    expect(resolveModelAsset('deepseek-v4', null, 'fallback').key).toContain('deepseek-color.png');
    expect(resolveModelAsset('grok-4', 'xai', 'fallback').key).toContain('grok.png');
  });

  it('prefers custom RPC_MODEL_ASSET_MAP URLs or keys when provided', () => {
    const res = resolveModelAsset('ag/gemini-4-hydrogen', 'custom', 'fallback', {
      gemini: 'https://example.com/icons/gemini.png',
    });
    expect(res.key).toBe('https://example.com/icons/gemini.png');
    expect(res.label).toBe('ag/gemini-4-hydrogen');
  });

  it('falls back cleanly when model is unknown or empty', () => {
    expect(resolveModelAsset(null, null, 'hermes-active').key).toBe('hermes-active');
    expect(resolveModelAsset('local-custom-model', null, 'hermes-active').key).toBe('hermes-active');
  });
});
