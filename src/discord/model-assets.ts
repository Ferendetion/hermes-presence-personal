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
  {
    patterns: ['claude', 'anthropic'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/claude-color.png',
    label: 'Claude (Anthropic)',
  },
  {
    patterns: ['gpt', 'openai', 'o1', 'o3', 'o4', 'codex'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/openai.png',
    label: 'OpenAI',
  },
  {
    patterns: ['gemini', 'google', 'vertex'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/gemini-color.png',
    label: 'Gemini (Google)',
  },
  {
    patterns: ['deepseek'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/deepseek-color.png',
    label: 'DeepSeek',
  },
  {
    patterns: ['grok', 'xai'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/grok.png',
    label: 'Grok (xAI)',
  },
  {
    patterns: ['llama', 'meta'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/meta-color.png',
    label: 'Llama (Meta)',
  },
  {
    patterns: ['qwen'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/qwen-color.png',
    label: 'Qwen',
  },
  {
    patterns: ['mistral', 'mixtral', 'codestral'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/mistral-color.png',
    label: 'Mistral',
  },
  {
    patterns: ['ollama'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/ollama.png',
    label: 'Ollama',
  },
  {
    patterns: ['kimi', 'moonshot'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/kimi-color.png',
    label: 'Kimi',
  },
  {
    patterns: ['glm', 'zai'],
    assetKey: 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/zai.png',
    label: 'GLM',
  },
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
