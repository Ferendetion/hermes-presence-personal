use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelAssetInfo {
    pub key: String,
    pub label: String,
}

struct ModelMatcher {
    patterns: &'static [&'static str],
    asset_key: &'static str,
    label: &'static str,
}

const MODEL_MATCHERS: &[ModelMatcher] = &[
    ModelMatcher {
        patterns: &["claude", "anthropic"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/claude-color.png",
        label: "Claude (Anthropic)",
    },
    ModelMatcher {
        patterns: &["gpt", "openai", "o1", "o3", "o4", "codex"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/openai.png",
        label: "OpenAI",
    },
    ModelMatcher {
        patterns: &["gemini", "google", "vertex"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/gemini-color.png",
        label: "Gemini (Google)",
    },
    ModelMatcher {
        patterns: &["deepseek"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/deepseek-color.png",
        label: "DeepSeek",
    },
    ModelMatcher {
        patterns: &["grok", "xai"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/grok.png",
        label: "Grok (xAI)",
    },
    ModelMatcher {
        patterns: &["llama", "meta"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/meta-color.png",
        label: "Llama (Meta)",
    },
    ModelMatcher {
        patterns: &["qwen"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/qwen-color.png",
        label: "Qwen",
    },
    ModelMatcher {
        patterns: &["mistral", "mixtral", "codestral"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/mistral-color.png",
        label: "Mistral",
    },
    ModelMatcher {
        patterns: &["ollama"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/ollama.png",
        label: "Ollama",
    },
    ModelMatcher {
        patterns: &["kimi", "moonshot"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/kimi-color.png",
        label: "Kimi",
    },
    ModelMatcher {
        patterns: &["glm", "zai"],
        asset_key: "https://cdn.jsdelivr.net/npm/@lobehub/icons-static-png@latest/dark/zai.png",
        label: "GLM",
    },
];

pub fn resolve_model_asset(
    model: Option<&str>,
    provider: Option<&str>,
    fallback_key: &str,
    custom_map: &BTreeMap<String, String>,
) -> ModelAssetInfo {
    let haystack = format!("{} {}", provider.unwrap_or(""), model.unwrap_or(""))
        .to_lowercase()
        .trim()
        .to_string();

    if haystack.is_empty() {
        return ModelAssetInfo {
            key: fallback_key.to_string(),
            label: "Hermes Agent".to_string(),
        };
    }

    for (pattern, custom_url_or_key) in custom_map {
        let trimmed = custom_url_or_key.trim();
        if haystack.contains(&pattern.to_lowercase()) && !trimmed.is_empty() {
            return ModelAssetInfo {
                key: trimmed.to_string(),
                label: model.or(provider).unwrap_or("AI Model").to_string(),
            };
        }
    }

    for matcher in MODEL_MATCHERS {
        if matcher.patterns.iter().any(|p| haystack.contains(p)) {
            return ModelAssetInfo {
                key: matcher.asset_key.to_string(),
                label: model.unwrap_or(matcher.label).to_string(),
            };
        }
    }

    ModelAssetInfo {
        key: fallback_key.to_string(),
        label: model.or(provider).unwrap_or("AI Model").to_string(),
    }
}
