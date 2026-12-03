use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffortSource {
    Env,
    Config,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffortInfo {
    pub level: Option<String>,
    pub source: EffortSource,
}

fn normalize(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let unquoted = trimmed
        .strip_prefix('"')
        .or_else(|| trimmed.strip_prefix('\''))
        .unwrap_or(trimmed);
    let unquoted = unquoted
        .strip_suffix('"')
        .or_else(|| unquoted.strip_suffix('\''))
        .unwrap_or(unquoted);
    let cleaned = unquoted.to_lowercase();
    if cleaned.is_empty() {
        return None;
    }
    let mapped = match cleaned.as_str() {
        "none" => "none",
        "minimal" | "min" => "minimal",
        "low" => "low",
        "medium" | "med" => "medium",
        "high" => "high",
        "max" | "maximum" => "max",
        "thinking" | "think" => "thinking",
        other => return Some(other.to_string()),
    };
    Some(mapped.to_string())
}

pub fn read_effort(hermes_home: &str, env_map: &HashMap<String, String>) -> EffortInfo {
    if let Some(raw) = env_map.get("HERMES_REASONING_EFFORT") {
        if let Some(level) = normalize(raw) {
            return EffortInfo {
                level: Some(level),
                source: EffortSource::Env,
            };
        }
    }

    let candidates = [
        Path::new(hermes_home).join("config.yaml"),
        Path::new(hermes_home).join("cli-config.yaml"),
    ];

    for file in &candidates {
        if let Some(level) = read_effort_from_config(file) {
            return EffortInfo {
                level: Some(level),
                source: EffortSource::Config,
            };
        }
    }

    EffortInfo {
        level: None,
        source: EffortSource::None,
    }
}

fn read_effort_from_config(file: &Path) -> Option<String> {
    let text = fs::read_to_string(file).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let mut in_agent = false;
    let mut agent_indent = 0usize;

    for (i, line) in lines.iter().enumerate() {
        let trimmed_start = line.trim_start();
        if trimmed_start.is_empty() || trimmed_start.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed_start.len();

        if !in_agent {
            if line.trim_end() == "agent:" {
                in_agent = true;
                agent_indent = indent;
            }
            continue;
        }

        if indent <= agent_indent {
            break;
        }

        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("reasoning_effort:") else {
            continue;
        };

        let inline = rest.trim();
        if !inline.is_empty() {
            if let Some(direct) = normalize(inline) {
                return Some(direct);
            }
            continue;
        }

        let parent_indent = indent;
        for child in lines.iter().skip(i + 1) {
            let c_trimmed_start = child.trim_start();
            if c_trimmed_start.is_empty() || c_trimmed_start.starts_with('#') {
                continue;
            }
            let child_indent = child.len() - c_trimmed_start.len();
            if child_indent <= parent_indent {
                break;
            }
            let c_trimmed = child.trim();
            let val = c_trimmed
                .strip_prefix("effort:")
                .or_else(|| c_trimmed.strip_prefix("level:"));
            if let Some(v) = val {
                let v = v.trim();
                if !v.is_empty() {
                    if let Some(nested) = normalize(v) {
                        return Some(nested);
                    }
                }
            }
        }
    }

    None
}
