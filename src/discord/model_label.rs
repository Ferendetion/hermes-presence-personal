use regex::Regex;
use std::sync::OnceLock;

fn generic_patterns() -> &'static Vec<Regex> {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let raw = [
            r"^custom\b",
            r"^local\b",
            r"localhost",
            r"127\.0\.0\.1",
            r"0\.0\.0\.0",
            r"\[?::1\]?",
            r"^http\b",
            r"^https?\b",
            r"openai-compatible",
            r"^unknown$",
            r"^none$",
            r"^n/a$",
            r":\d{2,5}\b",
            r"\b(?:10|127)\.\d{1,3}\.\d{1,3}\.\d{1,3}\b",
            r"\b192\.168\.\d{1,3}\.\d{1,3}\b",
            r"\b172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}\b",
            r"\.local\b",
            r"^localhost-",
            r"^ollama\b",
            r"^lmstudio\b",
            r"^lm-studio\b",
            r"^vllm\b",
            r"^llama\.?cpp\b",
            r"^text-generation-webui\b",
            r"^jan\b",
            r"(?i-u)^kobold",
        ];
        raw.iter().map(|p| Regex::new(p).unwrap()).collect()
    })
}

pub fn is_generic_provider(provider: Option<&str>) -> bool {
    let Some(p) = provider else {
        return false;
    };
    let normalized = p.trim().to_lowercase();
    if normalized.is_empty() {
        return false;
    }
    generic_patterns().iter().any(|re| re.is_match(&normalized))
}

pub fn format_model_label(model: Option<&str>, provider: Option<&str>) -> Option<String> {
    let clean_model = model.unwrap_or("").trim();
    let clean_provider = provider.unwrap_or("").trim();

    if clean_model.is_empty() && clean_provider.is_empty() {
        return None;
    }
    if clean_model.is_empty() {
        return Some(clean_provider.to_string());
    }
    if clean_model.contains('/') {
        return Some(clean_model.to_string());
    }
    if clean_provider.is_empty() || is_generic_provider(Some(clean_provider)) {
        return Some(clean_model.to_string());
    }

    let lower_model = clean_model.to_lowercase();
    let lower_provider = clean_provider.to_lowercase();
    if lower_model.starts_with(&format!("{lower_provider}/")) || lower_model.contains(&lower_provider)
    {
        return Some(clean_model.to_string());
    }

    Some(format!("{clean_provider}/{clean_model}"))
}
