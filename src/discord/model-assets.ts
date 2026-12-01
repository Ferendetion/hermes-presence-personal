export interface ModelAssetInfo {
  key: string;
  label: string;
}

interface ModelMatcher {
  patterns: string[];
  assetKey: string;
  label: string;
}

const MODEL_MATCHERS: ModelMatcher[] = [
  { patterns: ['claude', 'anthropic'], assetKey: 'model-anthropic', label: 'Claude (Anthropic)' },
  { patterns: ['gpt', 'openai', 'o1', 'o3', 'o4', 'codex'], assetKey: 'model-openai', label: 'OpenAI' },
  { patterns: ['gemini', 'google', 'vertex'], assetKey: 'model-google', label: 'Gemini (Google)' },
  { patterns: ['deepseek'], assetKey: 'model-deepseek', label: 'DeepSeek' },
  { patterns: ['grok', 'xai'], assetKey: 'model-xai', label: 'Grok (xAI)' },
  { patterns: ['llama', 'meta'], assetKey: 'model-meta', label: 'Llama (Meta)' },
  { patterns: ['qwen'], assetKey: 'model-qwen', label: 'Qwen' },
  { patterns: ['mistral', 'mixtral', 'codestral'], assetKey: 'model-mistral', label: 'Mistral' },
  { patterns: ['ollama'], assetKey: 'model-ollama', label: 'Ollama' },
  { patterns: ['kimi', 'moonshot'], assetKey: 'model-kimi', label: 'Kimi' },
  { patterns: ['glm', 'zai'], assetKey: 'model-zai', label: 'GLM' },
];

export function resolveModelAsset(
  model: string | null,
  provider: string | null,
  fallbackKey: string,
  customMap: Record<string, string> = {},
): ModelAssetInfo {
  const haystack = `${provider ?? ''} ${model ?? ''}`.toLowerCase().trim();
  if (!haystack) {
    return { key: fallbackKey, label: 'Hermes Agent' };
  }

  for (const [pattern, customUrlOrKey] of Object.entries(customMap)) {
    if (haystack.includes(pattern.toLowerCase()) && customUrlOrKey.trim() !== '') {
      return {
        key: customUrlOrKey.trim(),
        label: model ?? provider ?? 'AI Model',
      };
    }
  }

  for (const matcher of MODEL_MATCHERS) {
    if (matcher.patterns.some((p) => haystack.includes(p))) {
      return {
        key: matcher.assetKey,
        label: model ?? matcher.label,
      };
    }
  }

  return {
    key: fallbackKey,
    label: model ?? provider ?? 'AI Model',
  };
}
