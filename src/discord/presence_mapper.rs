use crate::discord::model_assets::resolve_model_asset;
use crate::discord::model_label::format_model_label;
use crate::types::{ActivityKind, ActivitySnapshot, AppConfig, DiscordButton, DiscordPresencePayload};
use regex::Regex;
use std::sync::OnceLock;

const DISCORD_FIELD_MAX: usize = 128;

fn truncate_field(value: &str, max_utf16: usize) -> String {
    if value.encode_utf16().count() <= max_utf16 {
        return value.to_string();
    }
    let target = max_utf16.saturating_sub(1);
    let mut used = 0usize;
    let mut end_byte = 0usize;
    for (idx, ch) in value.char_indices() {
        let w = ch.len_utf16();
        if used + w > target {
            break;
        }
        used += w;
        end_byte = idx + ch.len_utf8();
    }
    format!("{}…", &value[..end_byte])
}

fn describe_activity(
    kind: ActivityKind,
    tool_label: Option<&str>,
    tool_emoji: Option<&str>,
) -> Option<String> {
    match kind {
        ActivityKind::Thinking => Some("🧠 Thinking".to_string()),
        ActivityKind::Completed => Some("✅ Task completed".to_string()),
        ActivityKind::Error => Some("⚠️ Encountered an error".to_string()),
        ActivityKind::Idle => None,
        _ => tool_label.map(|label| format!("{} {label}", tool_emoji.unwrap_or("🛠️"))),
    }
}

fn compact_model_label(label: Option<&str>, max_utf16: usize) -> Option<String> {
    static TAG_RE: OnceLock<Regex> = OnceLock::new();
    let re = TAG_RE.get_or_init(|| Regex::new(r"(?i-u):(free|beta|preview|latest)$").unwrap());

    let raw = label?.trim();
    if raw.is_empty() {
        return None;
    }
    let mut out = match raw.rfind('/') {
        Some(idx) if idx > 0 => &raw[idx + 1..],
        _ => raw,
    }
    .to_string();
    out = re.replace(&out, "").into_owned();
    Some(truncate_field(&out, max_utf16))
}

fn format_activity_heading(snapshot: &ActivitySnapshot) -> String {
    describe_activity(
        snapshot.kind,
        snapshot.tool_label.as_deref(),
        snapshot.tool_emoji.as_deref(),
    )
    .unwrap_or_else(|| "💤 Idle".to_string())
}

fn compact_effort(effort: &str) -> String {
    let normalized = effort.trim().to_lowercase();
    match normalized.as_str() {
        "minimal" | "minimum" => "min".to_string(),
        "medium" => "med".to_string(),
        "maximum" => "max".to_string(),
        "thinking" => "think".to_string(),
        _ => normalized.chars().take(5).collect(),
    }
}

fn format_en_us_int(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if neg {
        format!("-{formatted}")
    } else {
        formatted
    }
}

pub fn map_snapshot_to_presence(
    snapshot: &ActivitySnapshot,
    config: &AppConfig,
) -> DiscordPresencePayload {
    let display = &config.display;
    let privacy = &config.privacy;
    let heading = format_activity_heading(snapshot);

    let mut detail_parts = vec![heading];
    if snapshot.kind != ActivityKind::Idle {
        if let Some(ref title) = snapshot.session_title {
            if !privacy.hide_session_title {
                detail_parts.push(title.clone());
            } else if snapshot.active_session_count > 1 && !privacy.stealth_mode {
                detail_parts.push(format!("{} active tasks", snapshot.active_session_count));
            }
        } else if snapshot.active_session_count > 1 && !privacy.stealth_mode {
            detail_parts.push(format!("{} active tasks", snapshot.active_session_count));
        }
    }

    let details_joined = detail_parts.join(" · ");
    let details = truncate_field(
        if snapshot.kind == ActivityKind::Idle {
            &display.idle_text
        } else {
            &details_joined
        },
        DISCORD_FIELD_MAX,
    );

    let idle_model = if snapshot.kind == ActivityKind::Idle {
        snapshot.last_activity.as_ref().and_then(|la| la.model.as_deref())
    } else {
        None
    };
    let idle_provider = if snapshot.kind == ActivityKind::Idle {
        snapshot
            .last_activity
            .as_ref()
            .and_then(|la| la.provider.as_deref())
    } else {
        None
    };

    let mut state_parts: Vec<String> = Vec::new();
    if snapshot.kind != ActivityKind::Idle {
        if let Some(ref model) = snapshot.model {
            if !privacy.hide_model && !privacy.stealth_mode {
                let formatted = format_model_label(Some(model), snapshot.provider.as_deref());
                if let Some(compact) = compact_model_label(formatted.as_deref(), 20) {
                    state_parts.push(compact);
                }
            }
        }
        if snapshot.profile_name != "default" && !snapshot.profile_name.is_empty() && !privacy.stealth_mode
        {
            state_parts.push(format!("profile:{}", snapshot.profile_name));
        }
        if let Some(ref branch) = snapshot.git_branch {
            if !privacy.hide_git_branch && !privacy.stealth_mode {
                state_parts.push(format!("branch:{branch}"));
            }
        }
        if let (Some(inp), Some(outp)) = (snapshot.input_tokens, snapshot.output_tokens) {
            if !privacy.hide_tokens && !privacy.stealth_mode {
                let total = inp + outp;
                if total > 0 {
                    state_parts.push(format!("{} tok", format_en_us_int(total)));
                }
            }
        }
        if display.show_effort && !privacy.stealth_mode {
            if let Some(ref effort) = snapshot.effort {
                if !effort.is_empty() {
                    state_parts.push(compact_effort(effort));
                }
            }
        }
    }

    let idle_model_label =
        if snapshot.kind == ActivityKind::Idle && !privacy.hide_model && !privacy.stealth_mode {
            let formatted = format_model_label(idle_model, idle_provider);
            compact_model_label(formatted.as_deref(), 20)
        } else {
            None
        };

    let state_raw = if !state_parts.is_empty() {
        state_parts.join(" · ")
    } else if let Some(lbl) = idle_model_label {
        lbl
    } else if snapshot.kind == ActivityKind::Idle {
        "Hermes Agent".to_string()
    } else {
        "Hermes Agent active".to_string()
    };
    let state = truncate_field(&state_raw, DISCORD_FIELD_MAX);

    let start_timestamp = if display.show_elapsed_time {
        snapshot.started_at_ms.filter(|&ts| ts != 0)
    } else {
        None
    };

    let (large_image_key, large_image_text) = if !display.large_image_key.is_empty() {
        (
            Some(display.large_image_key.clone()),
            if !display.large_image_text.is_empty() {
                Some(truncate_field(&display.large_image_text, DISCORD_FIELD_MAX))
            } else {
                None
            },
        )
    } else {
        (None, None)
    };

    let effective_model = if snapshot.kind == ActivityKind::Idle {
        idle_model
    } else {
        snapshot.model.as_deref()
    };
    let effective_provider = if snapshot.kind == ActivityKind::Idle {
        idle_provider
    } else {
        snapshot.provider.as_deref()
    };

    let (small_image_key, small_image_text) = if display.model_icons_enabled
        && !privacy.hide_model
        && !privacy.stealth_mode
        && (effective_model.is_some() || effective_provider.is_some())
    {
        let fallback = if display.small_image_key.is_empty() {
            "hermes-active"
        } else {
            &display.small_image_key
        };
        let asset = resolve_model_asset(
            effective_model,
            effective_provider,
            fallback,
            &display.model_asset_map,
        );
        let label = format_model_label(effective_model, effective_provider)
            .unwrap_or_else(|| asset.label.clone());
        (
            Some(asset.key),
            Some(truncate_field(&label, DISCORD_FIELD_MAX)),
        )
    } else if !display.small_image_key.is_empty() && snapshot.kind != ActivityKind::Idle {
        let txt = if snapshot.is_live {
            "Live hook connected"
        } else {
            "SQLite monitor"
        };
        (
            Some(display.small_image_key.clone()),
            Some(truncate_field(txt, DISCORD_FIELD_MAX)),
        )
    } else {
        (None, None)
    };

    let buttons = if !privacy.hide_repo && !privacy.stealth_mode && !display.repo_url.is_empty() {
        Some(vec![DiscordButton {
            label: truncate_field(&display.repo_button_label, 32),
            url: display.repo_url.clone(),
        }])
    } else {
        None
    };

    DiscordPresencePayload {
        details,
        state,
        start_timestamp,
        large_image_key,
        large_image_text,
        small_image_key,
        small_image_text,
        buttons,
    }
}
