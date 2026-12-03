use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityKind {
    Thinking,
    Terminal,
    Reading,
    Writing,
    Browser,
    Tool,
    Idle,
    Completed,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Debug = 10,
    Info = 20,
    Warn = 30,
    Error = 40,
}

impl LogLevel {
    pub fn as_upper(self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyConfig {
    pub stealth_mode: bool,
    pub hide_session_title: bool,
    pub hide_model: bool,
    pub hide_tool: bool,
    pub hide_git_branch: bool,
    pub hide_tokens: bool,
    pub hide_repo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayConfig {
    pub large_image_key: String,
    pub large_image_text: String,
    pub small_image_key: String,
    pub model_icons_enabled: bool,
    pub model_asset_map: BTreeMap<String, String>,
    pub show_effort: bool,
    pub idle_text: String,
    pub show_elapsed_time: bool,
    pub repo_button_label: String,
    pub repo_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub discord_client_id: String,
    pub hermes_home: String,
    pub presence_file: String,
    pub poll_interval_ms: u64,
    pub rpc_min_update_interval_ms: u64,
    pub stale_session_seconds: u64,
    pub live_feed_ttl_seconds: u64,
    pub log_level: LogLevel,
    pub include_profiles: Vec<String>,
    pub excluded_profiles: Vec<String>,
    pub privacy: PrivacyConfig,
    pub display: DisplayConfig,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolClassification {
    pub kind: ActivityKind,
    pub label: String,
    pub emoji: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveFeedState {
    pub activity: ActivityKind,
    pub session_id: Option<String>,
    pub profile_name: Option<String>,
    pub platform: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub tool_name: Option<String>,
    pub started_at_ms: Option<i64>,
    pub pid: Option<i64>,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SqliteSessionRecord {
    pub id: String,
    pub source: String,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub profile_name: String,
    pub title: Option<String>,
    pub git_branch: Option<String>,
    pub started_at_ms: i64,
    pub last_activity_at_ms: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub latest_tool_name: Option<String>,
    pub latest_role: Option<String>,
    pub effort: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastActivity {
    pub kind: ActivityKind,
    pub tool_label: Option<String>,
    pub tool_emoji: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivitySnapshot {
    pub kind: ActivityKind,
    pub profile_name: String,
    pub platform: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub tool_name: Option<String>,
    pub tool_label: Option<String>,
    pub tool_emoji: Option<String>,
    pub session_title: Option<String>,
    pub git_branch: Option<String>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub active_session_count: usize,
    pub started_at_ms: Option<i64>,
    pub last_activity_at_ms: Option<i64>,
    pub is_live: bool,
    pub effort: Option<String>,
    pub last_activity: Option<LastActivity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscordButton {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordPresencePayload {
    pub details: String,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_timestamp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_image_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_image_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_image_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_image_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buttons: Option<Vec<DiscordButton>>,
}
