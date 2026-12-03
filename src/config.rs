use crate::types::{AppConfig, DisplayConfig, LogLevel, PrivacyConfig};
use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::path::{Path, PathBuf};

pub const DEFAULT_DISCORD_CLIENT_ID: &str = "1577330281378095155";
pub const PLACEHOLDER_CLIENT_ID: &str = "YOUR_DISCORD_APPLICATION_ID";

fn parse_bool(value: Option<&str>, fallback: bool) -> bool {
    let Some(v) = value else {
        return fallback;
    };
    let trimmed = v.trim();
    if trimmed.is_empty() {
        return fallback;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => fallback,
    }
}

fn parse_u64_bounded(value: Option<&str>, fallback: u64, min: u64) -> u64 {
    let Some(v) = value else {
        return fallback;
    };
    let trimmed = v.trim();
    if trimmed.is_empty() {
        return fallback;
    }
    match trimmed.parse::<i64>() {
        Ok(n) if n >= 0 && (n as u64) >= min => n as u64,
        _ => fallback,
    }
}

fn parse_csv(value: Option<&str>) -> Vec<String> {
    let Some(v) = value else {
        return Vec::new();
    };
    if v.trim().is_empty() {
        return Vec::new();
    }
    v.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_asset_map(value: Option<&str>) -> BTreeMap<String, String> {
    let Some(v) = value else {
        return BTreeMap::new();
    };
    let trimmed = v.trim();
    if trimmed.is_empty() {
        return BTreeMap::new();
    }
    let mut out = BTreeMap::new();
    if trimmed.starts_with('{') {
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(trimmed) {
            for (k, val) in map {
                if let Value::String(s) = val {
                    let sv = s.trim();
                    if !sv.is_empty() {
                        out.insert(k.trim().to_lowercase(), sv.to_string());
                    }
                }
            }
        }
        return out;
    }
    for pair in trimmed.split(',') {
        if let Some(eq_idx) = pair.find('=') {
            if eq_idx > 0 {
                let k = pair[..eq_idx].trim().to_lowercase();
                let val = pair[eq_idx + 1..].trim();
                if !k.is_empty() && !val.is_empty() {
                    out.insert(k, val.to_string());
                }
            }
        }
    }
    out
}

fn parse_log_level(value: Option<&str>, fallback: LogLevel) -> LogLevel {
    let normalized = value.unwrap_or("").trim().to_ascii_lowercase();
    match normalized.as_str() {
        "debug" => LogLevel::Debug,
        "info" => LogLevel::Info,
        "warn" => LogLevel::Warn,
        "error" => LogLevel::Error,
        _ => fallback,
    }
}

fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn resolve_abs_path(p: &str) -> String {
    let path = Path::new(p);
    if path.is_absolute() {
        path.to_string_lossy().into_owned()
    } else {
        env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
            .to_string_lossy()
            .into_owned()
    }
}

pub fn resolve_default_hermes_home(env_map: &HashMap<String, String>) -> String {
    if let Some(h) = env_map.get("HERMES_HOME") {
        if !h.trim().is_empty() {
            return resolve_abs_path(h.trim());
        }
    }
    if cfg!(windows) {
        let local_app_data = env_map
            .get("LOCALAPPDATA")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join("AppData").join("Local"));
        let win_default = local_app_data.join("hermes");
        if win_default.exists() {
            return win_default.to_string_lossy().into_owned();
        }
    }
    home_dir().join(".hermes").to_string_lossy().into_owned()
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CliArgs {
    pub env_path: Option<String>,
    pub client_id: Option<String>,
    pub hermes_home: Option<String>,
    pub poll_interval_ms: Option<u64>,
    pub profile: Option<String>,
    pub verbose: bool,
    pub dry_run: bool,
    pub stealth: bool,
    pub help: bool,
}

pub fn parse_cli_args(argv: &[String]) -> CliArgs {
    let mut args = CliArgs::default();
    let mut i = 0;
    while i < argv.len() {
        let token = argv[i].as_str();
        let next = argv.get(i + 1).map(|s| s.as_str());
        match token {
            "--env" => {
                if let Some(v) = next {
                    args.env_path = Some(v.to_string());
                    i += 1;
                }
            }
            "--client-id" => {
                if let Some(v) = next {
                    args.client_id = Some(v.to_string());
                    i += 1;
                }
            }
            "--hermes-home" => {
                if let Some(v) = next {
                    args.hermes_home = Some(v.to_string());
                    i += 1;
                }
            }
            "--poll-interval" => {
                if let Some(v) = next {
                    if let Ok(ms) = v.trim().parse::<u64>() {
                        if ms >= 500 {
                            args.poll_interval_ms = Some(ms);
                        }
                    }
                    i += 1;
                }
            }
            "--profile" => {
                if let Some(v) = next {
                    args.profile = Some(v.to_string());
                    i += 1;
                }
            }
            "--verbose" | "-v" => args.verbose = true,
            "--dry-run" | "-n" => args.dry_run = true,
            "--stealth" => args.stealth = true,
            "--help" | "-h" => args.help = true,
            _ => {}
        }
        i += 1;
    }
    args
}

pub fn load_process_env_with_dotenv(argv: &[String]) -> HashMap<String, String> {
    let cli = parse_cli_args(argv);
    let env_file = match &cli.env_path {
        Some(p) => PathBuf::from(resolve_abs_path(p)),
        None => env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".env"),
    };
    let mut map: HashMap<String, String> = env::vars().collect();
    if env_file.exists() {
        if let Ok(iter) = dotenvy::from_path_iter(&env_file) {
            for item in iter.flatten() {
                map.entry(item.0).or_insert(item.1);
            }
        }
    }
    map
}

pub fn load_config(argv: &[String], env_map: &HashMap<String, String>) -> AppConfig {
    let cli = parse_cli_args(argv);
    let get_env = |k: &str| env_map.get(k).map(|s| s.as_str());

    let hermes_home = match cli.hermes_home {
        Some(ref h) => resolve_abs_path(h),
        None => resolve_default_hermes_home(env_map),
    };

    let presence_file = match get_env("HERMES_PRESENCE_FILE") {
        Some(p) if !p.trim().is_empty() => resolve_abs_path(p.trim()),
        _ => Path::new(&hermes_home)
            .join("presence")
            .join("live-state.json")
            .to_string_lossy()
            .into_owned(),
    };

    let include_profiles = match cli.profile {
        Some(ref p) => {
            let trimmed = p.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![trimmed.to_string()]
            }
        }
        None => parse_csv(get_env("INCLUDE_PROFILES")),
    };

    let excluded_profiles = parse_csv(
        get_env("EXCLUDED_PROFILES").or(Some("routing-agent,hermes-admin")),
    );

    let dry_run = cli.dry_run || parse_bool(get_env("DRY_RUN"), false);
    let log_level = if cli.verbose {
        LogLevel::Debug
    } else {
        parse_log_level(get_env("LOG_LEVEL"), LogLevel::Info)
    };

    let discord_client_id = cli
        .client_id
        .as_deref()
        .or_else(|| get_env("DISCORD_CLIENT_ID"))
        .unwrap_or("")
        .trim()
        .to_string();
    let discord_client_id = if discord_client_id.is_empty() {
        DEFAULT_DISCORD_CLIENT_ID.to_string()
    } else {
        discord_client_id
    };

    let repo_button_label = get_env("RPC_REPO_BUTTON_LABEL")
        .unwrap_or("View Project")
        .trim();
    let repo_button_label = if repo_button_label.is_empty() {
        "View Project".to_string()
    } else {
        repo_button_label.to_string()
    };

    AppConfig {
        discord_client_id,
        hermes_home,
        presence_file,
        poll_interval_ms: cli
            .poll_interval_ms
            .unwrap_or_else(|| parse_u64_bounded(get_env("POLL_INTERVAL_MS"), 2000, 500)),
        rpc_min_update_interval_ms: parse_u64_bounded(
            get_env("RPC_MIN_UPDATE_INTERVAL_MS"),
            15000,
            1000,
        ),
        stale_session_seconds: parse_u64_bounded(get_env("STALE_SESSION_SECONDS"), 1800, 30),
        live_feed_ttl_seconds: parse_u64_bounded(get_env("LIVE_FEED_TTL_SECONDS"), 45, 5),
        log_level,
        include_profiles,
        excluded_profiles,
        privacy: PrivacyConfig {
            stealth_mode: cli.stealth || parse_bool(get_env("PRIVACY_STEALTH_MODE"), false),
            hide_session_title: parse_bool(get_env("PRIVACY_HIDE_SESSION_TITLE"), true),
            hide_model: parse_bool(get_env("PRIVACY_HIDE_MODEL"), false),
            hide_tool: parse_bool(get_env("PRIVACY_HIDE_TOOL"), false),
            hide_git_branch: parse_bool(get_env("PRIVACY_HIDE_GIT_BRANCH"), true),
            hide_tokens: parse_bool(get_env("PRIVACY_HIDE_TOKENS"), true),
            hide_repo: parse_bool(get_env("PRIVACY_HIDE_REPO"), true),
        },
        display: DisplayConfig {
            large_image_key: get_env("RPC_LARGE_IMAGE_KEY")
                .unwrap_or("https://files.catbox.moe/av2xhh.png")
                .trim()
                .to_string(),
            large_image_text: get_env("RPC_LARGE_IMAGE_TEXT")
                .unwrap_or("Hermes Agent")
                .trim()
                .to_string(),
            small_image_key: get_env("RPC_SMALL_IMAGE_KEY")
                .unwrap_or("https://files.catbox.moe/av2xhh.png")
                .trim()
                .to_string(),
            model_icons_enabled: parse_bool(get_env("RPC_MODEL_ICONS_ENABLED"), true),
            model_asset_map: parse_asset_map(get_env("RPC_MODEL_ASSET_MAP")),
            show_effort: parse_bool(get_env("RPC_SHOW_EFFORT"), true),
            idle_text: get_env("RPC_IDLE_TEXT")
                .unwrap_or("Idle — waiting for tasks")
                .trim()
                .to_string(),
            show_elapsed_time: parse_bool(get_env("RPC_SHOW_ELAPSED_TIME"), true),
            repo_button_label,
            repo_url: get_env("RPC_REPO_URL").unwrap_or("").trim().to_string(),
        },
        dry_run,
    }
}

pub fn validate_config(config: &AppConfig) -> Vec<String> {
    let mut errors = Vec::new();
    let re_digits = Regex::new(r"^\d{17,21}$").unwrap();
    let re_http = Regex::new(r"(?i)^https?://").unwrap();

    if !config.dry_run {
        if config.discord_client_id == PLACEHOLDER_CLIENT_ID {
            errors.push(
                "DISCORD_CLIENT_ID is still the placeholder. Remove it to use the shared default, or set your own Application ID.".to_string(),
            );
        } else if !re_digits.is_match(&config.discord_client_id) {
            errors.push(
                "DISCORD_CLIENT_ID must be a numeric Discord Application ID (17-21 digits)."
                    .to_string(),
            );
        }
    }
    if !config.display.repo_url.is_empty() && !re_http.is_match(&config.display.repo_url) {
        errors.push("RPC_REPO_URL must start with http:// or https://.".to_string());
    }
    errors
}
