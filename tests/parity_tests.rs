use hermes_presence_personal::config::{DEFAULT_DISCORD_CLIENT_ID, load_config, validate_config};
use hermes_presence_personal::discord::model_assets::resolve_model_asset;
use hermes_presence_personal::discord::model_label::{format_model_label, is_generic_provider};
use hermes_presence_personal::discord::presence_mapper::map_snapshot_to_presence;
use hermes_presence_personal::discord::rpc_client::DiscordRpcManager;
use hermes_presence_personal::hermes::effort::{EffortSource, read_effort};
use hermes_presence_personal::hermes::sqlite_monitor::scan_all_profile_databases;
use hermes_presence_personal::hermes::tool_classifier::classify_tool;
use hermes_presence_personal::logger::Logger;
use hermes_presence_personal::state::activity_manager::{ActivityManager, now_ms};
use hermes_presence_personal::state::pause::{is_paused, pause_file, set_paused};
use hermes_presence_personal::types::{
    ActivityKind, ActivitySnapshot, DiscordPresencePayload, LastActivity, LogLevel,
};
use rusqlite::Connection;
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{seq}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self { path: dir }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn env_from(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn args_from(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

// --- config.test.ts (5 tests) ---

#[test]
fn config_enables_privacy_first_defaults() {
    let config = load_config(&[], &HashMap::new());
    assert!(!config.privacy.stealth_mode);
    assert!(config.privacy.hide_session_title);
    assert!(config.privacy.hide_git_branch);
    assert!(config.privacy.hide_tokens);
    assert!(config.privacy.hide_repo);
    assert_eq!(config.excluded_profiles, vec!["routing-agent", "hermes-admin"]);
}

#[test]
fn config_falls_back_to_default_client_id() {
    let config = load_config(&[], &HashMap::new());
    assert_eq!(config.discord_client_id, DEFAULT_DISCORD_CLIENT_ID);
    assert!(validate_config(&config).is_empty());
}

#[test]
fn config_allows_override_client_id() {
    let env = env_from(&[("DISCORD_CLIENT_ID", "123456789012345678")]);
    let config = load_config(&[], &env);
    assert_eq!(config.discord_client_id, "123456789012345678");
    assert!(validate_config(&config).is_empty());
}

#[test]
fn config_rejects_non_numeric_client_id() {
    let env = env_from(&[("DISCORD_CLIENT_ID", "not-a-snowflake")]);
    let config = load_config(&[], &env);
    let errors = validate_config(&config);
    assert!(errors.contains(&"DISCORD_CLIENT_ID must be a numeric Discord Application ID (17-21 digits).".to_string()));
}

#[test]
fn config_allows_dry_run_without_client_id() {
    let argv = args_from(&["--dry-run", "--stealth", "--profile", "coding"]);
    let config = load_config(&argv, &HashMap::new());
    assert!(config.dry_run);
    assert!(config.privacy.stealth_mode);
    assert_eq!(config.include_profiles, vec!["coding"]);
    assert!(validate_config(&config).is_empty());
}

// --- tool-classifier.test.ts (3 tests) ---

#[test]
fn tool_classifier_known_tools() {
    assert_eq!(classify_tool(Some("terminal")).kind, ActivityKind::Terminal);
    assert_eq!(classify_tool(Some("read_file")).kind, ActivityKind::Reading);
    assert_eq!(classify_tool(Some("write_file")).kind, ActivityKind::Writing);
    assert_eq!(classify_tool(Some("patch")).kind, ActivityKind::Writing);
    assert_eq!(classify_tool(Some("browser_exec")).kind, ActivityKind::Browser);
}

#[test]
fn tool_classifier_mcp_tools() {
    let res = classify_tool(Some("mcp__github__create_issue"));
    assert_eq!(res.kind, ActivityKind::Tool);
    assert!(res.label.contains("github"));
    assert_eq!(res.emoji, "🔌");
}

#[test]
fn tool_classifier_unknown_or_empty() {
    assert_eq!(classify_tool(None).kind, ActivityKind::Tool);
    assert!(classify_tool(Some("custom_analyzer")).label.contains("custom_analyzer"));
}

// --- model-label.test.ts (8 tests) ---

#[test]
fn model_label_drops_local_custom_providers() {
    assert_eq!(
        format_model_label(
            Some("tokenharbor/deepseek-v4.1-flash:free"),
            Some("custom:local-(localhost:20128)")
        ),
        Some("tokenharbor/deepseek-v4.1-flash:free".to_string())
    );
    assert_eq!(
        format_model_label(Some("deepseek-v4.1-flash:free"), Some("custom")),
        Some("deepseek-v4.1-flash:free".to_string())
    );
    assert_eq!(
        format_model_label(Some("qwen3-coder"), Some("local")),
        Some("qwen3-coder".to_string())
    );
    assert_eq!(
        format_model_label(Some("mistral-small"), Some("http://127.0.0.1:8080/v1")),
        Some("mistral-small".to_string())
    );
}

#[test]
fn model_label_keeps_namespaced_models() {
    assert_eq!(
        format_model_label(Some("ag/gemini-4-hydrogen"), Some("antigravity")),
        Some("ag/gemini-4-hydrogen".to_string())
    );
    assert_eq!(
        format_model_label(Some("openai/gpt-5"), Some("openai")),
        Some("openai/gpt-5".to_string())
    );
}

#[test]
fn model_label_shows_meaningful_provider() {
    assert_eq!(
        format_model_label(Some("gpt-5"), Some("openai")),
        Some("openai/gpt-5".to_string())
    );
    assert_eq!(
        format_model_label(Some("claude-4"), Some("anthropic")),
        Some("anthropic/claude-4".to_string())
    );
}

#[test]
fn model_label_never_duplicates_provider() {
    assert_eq!(
        format_model_label(Some("openai/gpt-5"), Some("openai")),
        Some("openai/gpt-5".to_string())
    );
    assert_eq!(
        format_model_label(Some("gpt-5"), Some("gpt-5")),
        Some("gpt-5".to_string())
    );
}

#[test]
fn model_label_falls_back_when_model_missing() {
    assert_eq!(format_model_label(None, Some("openai")), Some("openai".to_string()));
    assert_eq!(format_model_label(None, None), None);
    assert_eq!(format_model_label(Some(""), Some("")), None);
}

#[test]
fn model_label_detects_generic_providers() {
    assert!(is_generic_provider(Some("custom:local-(localhost:20128)")));
    assert!(is_generic_provider(Some("Custom")));
    assert!(is_generic_provider(Some("openai-compatible")));
    assert!(is_generic_provider(Some("unknown")));
    assert!(!is_generic_provider(Some("openai")));
    assert!(!is_generic_provider(Some("antigravity")));
    assert!(!is_generic_provider(None));
}

#[test]
fn model_label_catches_every_local_host_form() {
    let local_providers = [
        "custom",
        "custom:local-(localhost:20128)",
        "local",
        "local-server",
        "localhost",
        "localhost:8080",
        "http://127.0.0.1:1234/v1",
        "http://[::1]:11434",
        "0.0.0.0:8000",
        "proxy-(192.168.1.9:8080)",
        "llm-box.local",
        "ollama",
        "lmstudio",
        "vllm",
        "llama.cpp",
        "text-generation-webui",
        "jan",
        "koboldcpp",
    ];
    for p in local_providers {
        assert!(is_generic_provider(Some(p)), "expected generic: {p}");
        assert_eq!(format_model_label(Some("some-model"), Some(p)), Some("some-model".to_string()));
    }
}

#[test]
fn model_label_keeps_real_remote_providers() {
    for p in ["openai", "anthropic", "antigravity", "openrouter", "xai", "google"] {
        assert!(!is_generic_provider(Some(p)), "expected non-generic: {p}");
    }
    assert_eq!(
        format_model_label(Some("sonnet-4"), Some("anthropic")),
        Some("anthropic/sonnet-4".to_string())
    );
}

// --- model-assets.test.ts (3 tests) ---

#[test]
fn model_assets_maps_major_models() {
    let empty = BTreeMap::new();
    assert!(resolve_model_asset(Some("gpt-5"), Some("openai"), "fallback", &empty).key.contains("openai.png"));
    assert!(resolve_model_asset(Some("claude-4-sonnet"), Some("anthropic"), "fallback", &empty).key.contains("claude-color.png"));
    assert!(resolve_model_asset(Some("gemini-2.5-pro"), Some("google"), "fallback", &empty).key.contains("gemini-color.png"));
    assert!(resolve_model_asset(Some("deepseek-v4"), None, "fallback", &empty).key.contains("deepseek-color.png"));
    assert!(resolve_model_asset(Some("grok-4"), Some("xai"), "fallback", &empty).key.contains("grok.png"));
}

#[test]
fn model_assets_prefers_custom_map() {
    let mut map = BTreeMap::new();
    map.insert("gemini".to_string(), "https://example.com/icons/gemini.png".to_string());
    let res = resolve_model_asset(Some("ag/gemini-4-hydrogen"), Some("custom"), "fallback", &map);
    assert_eq!(res.key, "https://example.com/icons/gemini.png");
    assert_eq!(res.label, "ag/gemini-4-hydrogen");
}

#[test]
fn model_assets_falls_back_cleanly() {
    let empty = BTreeMap::new();
    assert_eq!(resolve_model_asset(None, None, "hermes-active", &empty).key, "hermes-active");
    assert_eq!(resolve_model_asset(Some("local-custom-model"), None, "hermes-active", &empty).key, "hermes-active");
}

// --- effort.test.ts (6 tests) ---

#[test]
fn effort_reads_from_config_yaml() {
    let dir = TempDir::new("hermes-effort");
    fs::write(dir.path.join("config.yaml"), "_config_version: 50\nagent:\n  max_turns: 500\n  reasoning_effort: medium\n  verbose: false\n").unwrap();
    assert_eq!(read_effort(dir.path.to_str().unwrap(), &HashMap::new()).level, Some("medium".to_string()));
}

#[test]
fn effort_supports_quoted_and_uppercase() {
    let dir = TempDir::new("hermes-effort");
    fs::write(dir.path.join("config.yaml"), "agent:\n  reasoning_effort: \"HIGH\"\n").unwrap();
    assert_eq!(read_effort(dir.path.to_str().unwrap(), &HashMap::new()).level, Some("high".to_string()));
}

#[test]
fn effort_supports_dict_form() {
    let dir = TempDir::new("hermes-effort");
    fs::write(dir.path.join("config.yaml"), "agent:\n  reasoning_effort:\n    effort: thinking\n").unwrap();
    assert_eq!(read_effort(dir.path.to_str().unwrap(), &HashMap::new()).level, Some("thinking".to_string()));
}

#[test]
fn effort_ignores_outside_agent_block() {
    let dir = TempDir::new("hermes-effort");
    fs::write(dir.path.join("config.yaml"), "other:\n  reasoning_effort: low\nagent:\n  max_turns: 10\n").unwrap();
    assert_eq!(read_effort(dir.path.to_str().unwrap(), &HashMap::new()).level, None);
}

#[test]
fn effort_prefers_env_over_config() {
    let dir = TempDir::new("hermes-effort");
    fs::write(dir.path.join("config.yaml"), "agent:\n  reasoning_effort: low\n").unwrap();
    let env = env_from(&[("HERMES_REASONING_EFFORT", "max")]);
    let info = read_effort(dir.path.to_str().unwrap(), &env);
    assert_eq!(info.level, Some("max".to_string()));
    assert_eq!(info.source, EffortSource::Env);
}

#[test]
fn effort_returns_none_when_unconfigured() {
    let dir = TempDir::new("hermes-effort-empty");
    assert_eq!(read_effort(dir.path.to_str().unwrap(), &HashMap::new()).level, None);
}

// --- pause.test.ts (3 tests) ---

#[test]
fn pause_inactive_by_default() {
    let dir = TempDir::new("hermes-pause");
    let pf = dir.path.join("live-state.json");
    let pf_str = pf.to_str().unwrap();
    assert!(!is_paused(pf_str));
    assert!(!pause_file(pf_str).exists());
}

#[test]
fn pause_writes_and_removes_flag() {
    let dir = TempDir::new("hermes-pause");
    let pf = dir.path.join("live-state.json");
    let pf_str = pf.to_str().unwrap();
    set_paused(pf_str, true).unwrap();
    assert!(is_paused(pf_str));
    set_paused(pf_str, false).unwrap();
    assert!(!is_paused(pf_str));
}

#[test]
fn pause_tolerates_resuming_twice() {
    let dir = TempDir::new("hermes-pause");
    let pf = dir.path.join("live-state.json");
    set_paused(pf.to_str().unwrap(), false).unwrap();
}

// --- rpc-client.test.ts (1 test) ---

#[test]
fn rpc_client_throttles_updates_in_dry_run() {
    let argv = args_from(&["--dry-run"]);
    let env = env_from(&[("RPC_MIN_UPDATE_INTERVAL_MS", "15000")]);
    let config = load_config(&argv, &env);
    let logger = Logger::new(LogLevel::Error);
    let mut rpc = DiscordRpcManager::new(config, logger);
    rpc.start();

    let payload_a = DiscordPresencePayload {
        details: "Thinking".to_string(),
        state: "Hermes Agent".to_string(),
        start_timestamp: None,
        large_image_key: None,
        large_image_text: None,
        small_image_key: None,
        small_image_text: None,
        buttons: None,
    };
    let payload_b = DiscordPresencePayload {
        details: "Reading".to_string(),
        state: "Hermes Agent".to_string(),
        start_timestamp: None,
        large_image_key: None,
        large_image_text: None,
        small_image_key: None,
        small_image_text: None,
        buttons: None,
    };

    assert!(rpc.update_presence(&payload_a, 100_000));
    assert!(!rpc.update_presence(&payload_b, 105_000));
    assert!(rpc.update_presence(&payload_b, 116_000));
    rpc.stop();
}

// --- presence-mapper.test.ts (10 tests) ---

fn base_snapshot() -> ActivitySnapshot {
    ActivitySnapshot {
        kind: ActivityKind::Terminal,
        profile_name: "default".to_string(),
        platform: Some("cli".to_string()),
        model: Some("gpt-5".to_string()),
        provider: Some("openai".to_string()),
        tool_name: Some("terminal".to_string()),
        tool_label: Some("Running terminal command".to_string()),
        tool_emoji: Some("💻".to_string()),
        session_title: None,
        git_branch: None,
        input_tokens: None,
        output_tokens: None,
        active_session_count: 1,
        started_at_ms: Some(1_750_000_000_000),
        last_activity_at_ms: Some(1_750_000_010_000),
        is_live: true,
        effort: None,
        last_activity: None,
    }
}

#[test]
fn mapper_shows_effort_instead_of_live_badge() {
    let config = load_config(&args_from(&["--dry-run"]), &env_from(&[("PRIVACY_HIDE_MODEL", "false")]));
    let mut snap = base_snapshot();
    snap.effort = Some("medium".to_string());
    let payload = map_snapshot_to_presence(&snap, &config);
    assert!(payload.state.contains("med"));
    assert!(!payload.state.contains("effort"));
    assert!(!payload.state.contains("live"));
}

#[test]
fn mapper_drops_effort_when_disabled() {
    let config = load_config(&args_from(&["--dry-run"]), &env_from(&[("RPC_SHOW_EFFORT", "false")]));
    let mut snap = base_snapshot();
    snap.effort = Some("high".to_string());
    let payload = map_snapshot_to_presence(&snap, &config);
    assert!(!payload.state.contains("high"));
}

#[test]
fn mapper_formats_active_presence() {
    let config = load_config(&args_from(&["--dry-run"]), &env_from(&[("PRIVACY_HIDE_MODEL", "false")]));
    let mut snap = base_snapshot();
    snap.profile_name = "project".to_string();
    snap.effort = Some("high".to_string());
    let payload = map_snapshot_to_presence(&snap, &config);
    assert!(payload.details.contains("Running terminal command"));
    assert!(payload.state.contains("gpt-5"));
    assert!(payload.state.contains("high"));
    assert!(!payload.state.contains("profile:"));
    assert!(!payload.state.contains("live"));
    assert_eq!(payload.start_timestamp, Some(1_750_000_000_000));
}

#[test]
fn mapper_single_global_timer() {
    let config = load_config(&args_from(&["--dry-run"]), &HashMap::new());
    let kinds = [
        ActivityKind::Thinking,
        ActivityKind::Terminal,
        ActivityKind::Reading,
        ActivityKind::Writing,
        ActivityKind::Browser,
        ActivityKind::Tool,
        ActivityKind::Completed,
        ActivityKind::Error,
        ActivityKind::Idle,
    ];
    let stamps: HashSet<Option<i64>> = kinds
        .iter()
        .map(|&k| {
            let mut s = base_snapshot();
            s.kind = k;
            map_snapshot_to_presence(&s, &config).start_timestamp
        })
        .collect();
    assert_eq!(stamps.len(), 1);
    assert!(stamps.contains(&Some(1_750_000_000_000)));
}

#[test]
fn mapper_shows_only_model_while_idle() {
    let config = load_config(&args_from(&["--dry-run"]), &HashMap::new());
    let mut snap = base_snapshot();
    snap.kind = ActivityKind::Idle;
    snap.model = None;
    snap.provider = None;
    snap.tool_name = None;
    snap.tool_label = None;
    snap.tool_emoji = Some("💤".to_string());
    snap.last_activity = Some(LastActivity {
        kind: ActivityKind::Reading,
        tool_label: Some("Reading files".to_string()),
        tool_emoji: Some("📖".to_string()),
        model: Some("tokenharbor/deepseek-v4.1-flash:free".to_string()),
        provider: Some("custom:local-(localhost:20128)".to_string()),
    });
    let payload = map_snapshot_to_presence(&snap, &config);
    assert_eq!(payload.details, config.display.idle_text);
    assert_eq!(payload.state, "deepseek-v4.1-flash");
    assert!(!payload.state.contains("Last"));
}

#[test]
fn mapper_falls_back_to_app_name_while_idle() {
    let config = load_config(&args_from(&["--dry-run"]), &HashMap::new());
    let mut snap = base_snapshot();
    snap.kind = ActivityKind::Idle;
    snap.model = None;
    snap.provider = None;
    snap.last_activity = None;
    let payload = map_snapshot_to_presence(&snap, &config);
    assert_eq!(payload.state, "Hermes Agent");
}

#[test]
fn mapper_shows_last_used_model_icon_while_idle() {
    let config = load_config(&args_from(&["--dry-run"]), &HashMap::new());
    let mut snap = base_snapshot();
    snap.kind = ActivityKind::Idle;
    snap.model = None;
    snap.provider = None;
    snap.tool_name = None;
    snap.tool_label = None;
    snap.tool_emoji = Some("💤".to_string());
    snap.last_activity = Some(LastActivity {
        kind: ActivityKind::Terminal,
        tool_label: Some("Running terminal command".to_string()),
        tool_emoji: Some("💻".to_string()),
        model: Some("tokenharbor/deepseek-v4.1-flash:free".to_string()),
        provider: Some("custom:local-(localhost:20128)".to_string()),
    });
    let payload = map_snapshot_to_presence(&snap, &config);
    assert!(payload.small_image_key.as_deref().unwrap().contains("deepseek-color.png"));
    assert_eq!(payload.small_image_text.as_deref(), Some("tokenharbor/deepseek-v4.1-flash:free"));
}

#[test]
fn mapper_hides_idle_model_icon_when_private() {
    let config = load_config(&args_from(&["--dry-run"]), &env_from(&[("PRIVACY_HIDE_MODEL", "true")]));
    let mut snap = base_snapshot();
    snap.kind = ActivityKind::Idle;
    snap.model = None;
    snap.provider = None;
    snap.last_activity = Some(LastActivity {
        kind: ActivityKind::Terminal,
        tool_label: Some("Running terminal command".to_string()),
        tool_emoji: Some("💻".to_string()),
        model: Some("gpt-5".to_string()),
        provider: Some("openai".to_string()),
    });
    let payload = map_snapshot_to_presence(&snap, &config);
    assert!(payload.small_image_key.is_none());
}

#[test]
fn mapper_truncates_fields_exceeding_128() {
    let config = load_config(&args_from(&["--dry-run"]), &env_from(&[("PRIVACY_HIDE_SESSION_TITLE", "false")]));
    let mut snap = base_snapshot();
    snap.session_title = Some("A".repeat(200));
    let payload = map_snapshot_to_presence(&snap, &config);
    assert!(payload.details.encode_utf16().count() <= 128);
}

#[test]
fn mapper_includes_repo_button_only_when_allowed() {
    let hidden = load_config(
        &args_from(&["--dry-run"]),
        &env_from(&[("PRIVACY_HIDE_REPO", "true"), ("RPC_REPO_URL", "https://github.com/example/repo")]),
    );
    assert!(map_snapshot_to_presence(&base_snapshot(), &hidden).buttons.is_none());

    let shown = load_config(
        &args_from(&["--dry-run"]),
        &env_from(&[("PRIVACY_HIDE_REPO", "false"), ("RPC_REPO_URL", "https://github.com/example/repo")]),
    );
    let btns = map_snapshot_to_presence(&base_snapshot(), &shown).buttons.unwrap();
    assert_eq!(btns.len(), 1);
    assert_eq!(btns[0].label, "View Project");
    assert_eq!(btns[0].url, "https://github.com/example/repo");
}

// --- sqlite-monitor.test.ts (4 tests) ---

fn create_full_db(db_path: &Path) -> Connection {
    if let Some(p) = db_path.parent() {
        fs::create_dir_all(p).unwrap();
    }
    let db = Connection::open(db_path).unwrap();
    db.execute_batch(
        "CREATE TABLE sessions (
          id TEXT PRIMARY KEY,
          source TEXT NOT NULL,
          model TEXT,
          billing_provider TEXT,
          profile_name TEXT,
          title TEXT,
          git_branch TEXT,
          started_at REAL NOT NULL,
          ended_at REAL,
          last_activity_at REAL,
          last_activity_description TEXT,
          tool_call_count INTEGER DEFAULT 0,
          input_tokens INTEGER DEFAULT 0,
          output_tokens INTEGER DEFAULT 0
        );
        CREATE TABLE messages (
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          session_id TEXT NOT NULL,
          role TEXT NOT NULL,
          tool_name TEXT,
          timestamp REAL NOT NULL
        );",
    )
    .unwrap();
    db
}

#[test]
fn sqlite_returns_empty_when_missing() {
    let home = TempDir::new("hermes-rpc-sqlite");
    let sessions = scan_all_profile_databases(home.path.to_str().unwrap(), &[], &[], 1800, now_ms(), None);
    assert!(sessions.is_empty());
}

#[test]
fn sqlite_reads_active_sessions_across_profiles() {
    let home = TempDir::new("hermes-rpc-sqlite");
    let now_sec: f64 = 1_750_000_000.0;
    let now_m = 1_750_000_000_000_i64;

    let default_db = create_full_db(&home.path.join("state.db"));
    default_db.execute(
        "INSERT INTO sessions (id, source, model, billing_provider, profile_name, title, git_branch, started_at, last_activity_at, tool_call_count, input_tokens, output_tokens)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params!["s-active", "cli", "gpt-5", "openai", "default", "Secret Task", "main", now_sec - 120.0, now_sec - 5.0, 4, 100, 50],
    ).unwrap();
    default_db.execute(
        "INSERT INTO sessions (id, source, model, billing_provider, profile_name, started_at, last_activity_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params!["s-stale", "cli", "gpt-5", "openai", "default", now_sec - 5000.0, now_sec - 3600.0],
    ).unwrap();
    default_db.execute(
        "INSERT INTO messages (session_id, role, tool_name, timestamp) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["s-active", "tool", "terminal", now_sec - 5.0],
    ).unwrap();
    drop(default_db);

    let coding_db = create_full_db(&home.path.join("profiles").join("coding").join("state.db"));
    coding_db.execute(
        "INSERT INTO sessions (id, source, model, billing_provider, profile_name, started_at, last_activity_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params!["s-coding", "desktop", "claude-4", "anthropic", "coding", now_sec - 60.0, now_sec - 1.0],
    ).unwrap();
    drop(coding_db);

    let noisy_db = create_full_db(&home.path.join("profiles").join("routing-agent").join("state.db"));
    noisy_db.execute(
        "INSERT INTO sessions (id, source, model, billing_provider, profile_name, started_at, last_activity_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params!["s-noisy", "gateway", "mini", "openai", "routing-agent", now_sec - 10.0, now_sec],
    ).unwrap();
    drop(noisy_db);

    let sessions = scan_all_profile_databases(
        home.path.to_str().unwrap(),
        &[],
        &["routing-agent".to_string()],
        1800,
        now_m,
        None,
    );
    let ids: Vec<&str> = sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, vec!["s-coding", "s-active"]);
    assert_eq!(sessions[1].latest_tool_name.as_deref(), Some("terminal"));
    assert_eq!(sessions[1].input_tokens, 100);
}

#[test]
fn sqlite_reads_per_session_effort() {
    let home = TempDir::new("hermes-rpc-sqlite");
    let now_sec: f64 = 1_750_000_000.0;
    let db = Connection::open(home.path.join("state.db")).unwrap();
    db.execute_batch("CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at REAL NOT NULL, model_config TEXT);").unwrap();
    let cfg = json!({ "model": "deepseek-v4.1", "reasoning_config": { "enabled": true, "effort": "high" } }).to_string();
    db.execute(
        "INSERT INTO sessions (id, started_at, model_config) VALUES (?1, ?2, ?3)",
        rusqlite::params!["s-effort", now_sec - 5.0, cfg],
    ).unwrap();
    drop(db);

    let sessions = scan_all_profile_databases(home.path.to_str().unwrap(), &[], &[], 1800, (now_sec as i64) * 1000, None);
    assert_eq!(sessions[0].effort.as_deref(), Some("high"));
}

#[test]
fn sqlite_handles_minimal_schema() {
    let home = TempDir::new("hermes-rpc-sqlite");
    let now_sec: f64 = 1_750_000_000.0;
    let db = Connection::open(home.path.join("state.db")).unwrap();
    db.execute_batch("CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at REAL NOT NULL);").unwrap();
    db.execute("INSERT INTO sessions (id, started_at) VALUES (?1, ?2)", rusqlite::params!["s-min", now_sec - 10.0]).unwrap();
    drop(db);

    let sessions = scan_all_profile_databases(home.path.to_str().unwrap(), &[], &[], 1800, (now_sec as i64) * 1000, None);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "s-min");
    assert_eq!(sessions[0].profile_name, "default");
}

// --- activity-manager.test.ts (11 tests) ---

fn make_mgr_env() -> (TempDir, PathBuf) {
    let dir = TempDir::new("hermes-rpc-mgr");
    let pf = dir.path.join("presence").join("live-state.json");
    fs::create_dir_all(pf.parent().unwrap()).unwrap();
    (dir, pf)
}

#[test]
fn mgr_returns_idle_when_empty() {
    let (home, pf) = make_mgr_env();
    let cfg = load_config(
        &args_from(&["--dry-run"]),
        &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]),
    );
    let mut mgr = ActivityManager::new(cfg, None);
    assert_eq!(mgr.collect(now_ms()).kind, ActivityKind::Idle);
}

#[test]
fn mgr_prefers_fresh_live_feed_and_classifies_tools() {
    let (home, pf) = make_mgr_env();
    let now = now_ms();
    fs::write(
        &pf,
        json!({
            "version": 1, "source": "plugin", "event": "pre_tool_call",
            "activity": "tool", "sessionId": "sess-1", "profileName": "default",
            "platform": "cli", "model": "gpt-5", "provider": "openai",
            "toolName": "write_file", "startedAtMs": now - 5000, "updatedAtMs": now - 1000
        }).to_string(),
    ).unwrap();
    let cfg = load_config(
        &args_from(&["--dry-run"]),
        &env_from(&[
            ("HERMES_HOME", home.path.to_str().unwrap()),
            ("HERMES_PRESENCE_FILE", pf.to_str().unwrap()),
            ("PRIVACY_HIDE_MODEL", "false"),
            ("PRIVACY_HIDE_TOOL", "false"),
        ]),
    );
    let mut mgr = ActivityManager::new(cfg, None);
    let snap = mgr.collect(now);
    assert_eq!(snap.kind, ActivityKind::Writing);
    assert!(snap.is_live);
    assert_eq!(snap.model.as_deref(), Some("gpt-5"));
    assert_eq!(snap.tool_emoji.as_deref(), Some("✍️"));
}

#[test]
fn mgr_redacts_in_stealth_mode() {
    let (home, pf) = make_mgr_env();
    let now = now_ms();
    fs::write(
        &pf,
        json!({
            "version": 1, "source": "gateway-hook", "event": "agent:step",
            "activity": "tool", "sessionId": "sess-2", "profileName": "coding",
            "platform": "telegram", "model": "claude-4", "provider": "anthropic",
            "toolName": "terminal", "startedAtMs": now - 5000, "updatedAtMs": now - 500
        }).to_string(),
    ).unwrap();
    let cfg = load_config(
        &args_from(&["--dry-run", "--stealth"]),
        &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]),
    );
    let mut mgr = ActivityManager::new(cfg, None);
    let snap = mgr.collect(now);
    assert!(snap.model.is_none());
    assert!(snap.provider.is_none());
    assert!(snap.tool_name.is_none());
    assert_eq!(snap.profile_name, "default");
    assert_eq!(snap.tool_label.as_deref(), Some("Working on a task"));
}

#[test]
fn mgr_keeps_started_at_constant_across_sessions() {
    let (home, pf) = make_mgr_env();
    let t0 = 1_750_000_000_000_i64;
    fs::write(&pf, json!({"version":1,"source":"plugin","event":"on_session_start","activity":"thinking","sessionId":"sess-A","model":"gpt-5","startedAtMs":t0,"updatedAtMs":t0}).to_string()).unwrap();
    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let mut mgr = ActivityManager::new(cfg, None);
    assert_eq!(mgr.collect(t0 + 1000).started_at_ms, Some(t0));

    fs::write(&pf, json!({"version":1,"source":"plugin","event":"on_session_start","activity":"thinking","sessionId":"sess-B","model":"claude-4","startedAtMs":t0,"updatedAtMs":t0+61_000}).to_string()).unwrap();
    let second = mgr.collect(t0 + 62_000);
    assert_eq!(second.model.as_deref(), Some("claude-4"));
    assert_eq!(second.started_at_ms, Some(t0));
}

#[test]
fn mgr_keeps_timer_across_agent_switches_same_pid() {
    let (home, pf) = make_mgr_env();
    let boot = 1_750_000_000_000_i64;
    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let mut mgr = ActivityManager::new(cfg, None);
    fs::write(&pf, json!({"version":1,"source":"plugin","event":"pre_api_request","activity":"thinking","sessionId":"s1","startedAtMs":boot,"updatedAtMs":boot+1000,"pid":4242}).to_string()).unwrap();
    assert_eq!(mgr.collect(boot + 2000).started_at_ms, Some(boot));
    fs::write(&pf, json!({"version":1,"source":"plugin","event":"pre_api_request","activity":"thinking","sessionId":"s2","startedAtMs":boot+900_000,"updatedAtMs":boot+900_001,"pid":4242}).to_string()).unwrap();
    assert_eq!(mgr.collect(boot + 900_002).started_at_ms, Some(boot));
}

#[test]
fn mgr_does_not_reset_on_parallel_process() {
    let (home, pf) = make_mgr_env();
    let boot = 1_750_000_000_000_i64;
    fs::write(pf.parent().unwrap().join("anchor.json"), json!({"startedAtMs": boot, "pid": std::process::id()}).to_string()).unwrap();
    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let mut mgr = ActivityManager::new(cfg, None);
    fs::write(&pf, json!({"version":1,"source":"plugin","event":"pre_api_request","activity":"thinking","sessionId":"gw","startedAtMs":boot+1_200_000,"updatedAtMs":boot+1_200_001,"pid":std::process::id()}).to_string()).unwrap();
    assert_eq!(mgr.collect(boot + 1_200_002).started_at_ms, Some(boot));
}

#[test]
fn mgr_keeps_timer_on_new_hermes_process() {
    let (home, pf) = make_mgr_env();
    let boot = 1_750_000_000_000_i64;
    fs::write(pf.parent().unwrap().join("anchor.json"), json!({"startedAtMs": boot, "pid": 0x7ffffff0}).to_string()).unwrap();
    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let mut mgr = ActivityManager::new(cfg, None);
    fs::write(&pf, json!({"version":1,"source":"plugin","event":"on_session_start","activity":"thinking","sessionId":"fresh","startedAtMs":boot+7_200_000,"updatedAtMs":boot+7_200_001,"pid":std::process::id()}).to_string()).unwrap();
    assert_eq!(mgr.collect(boot + 7_200_002).started_at_ms, Some(boot));
}

#[test]
fn mgr_keeps_clock_when_anchor_predates_pid() {
    let (home, pf) = make_mgr_env();
    let boot = 1_750_000_000_000_i64;
    fs::write(pf.parent().unwrap().join("anchor.json"), json!({"startedAtMs": boot}).to_string()).unwrap();
    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let mut mgr = ActivityManager::new(cfg, None);
    fs::write(&pf, json!({"version":1,"source":"plugin","event":"pre_api_request","activity":"thinking","sessionId":"s","startedAtMs":boot+5_000_000,"updatedAtMs":boot+5_000_001,"pid":std::process::id()}).to_string()).unwrap();
    assert_eq!(mgr.collect(boot + 5_000_002).started_at_ms, Some(boot));
}

#[test]
fn mgr_persists_anchor_across_restarts() {
    let (home, pf) = make_mgr_env();
    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let t0 = 1_750_000_000_000_i64;
    let mut first = ActivityManager::new(cfg.clone(), None);
    first.collect(t0);
    assert!(pf.parent().unwrap().join("anchor.json").exists());
    let mut second = ActivityManager::new(cfg, None);
    assert_eq!(second.collect(t0 + 5_000).started_at_ms, Some(t0));
}

#[test]
fn mgr_prefers_session_effort_over_global_config() {
    let (home, pf) = make_mgr_env();
    let now_sec: f64 = 1_750_000_000.0;
    let db = Connection::open(home.path.join("state.db")).unwrap();
    db.execute_batch("CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at REAL NOT NULL, model_config TEXT);").unwrap();
    db.execute(
        "INSERT INTO sessions (id, started_at, model_config) VALUES (?1, ?2, ?3)",
        rusqlite::params!["sess-high", now_sec - 10.0, json!({"reasoning_config":{"enabled":true,"effort":"high"}}).to_string()],
    ).unwrap();
    drop(db);
    fs::write(home.path.join("config.yaml"), "agent:\n  reasoning_effort: medium\n").unwrap();

    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let mut mgr = ActivityManager::new(cfg, None);
    assert_eq!(mgr.collect((now_sec as i64) * 1000).effort.as_deref(), Some("high"));
}

#[test]
fn mgr_remembers_last_activity_while_idle() {
    let (home, pf) = make_mgr_env();
    let cfg = load_config(&args_from(&["--dry-run"]), &env_from(&[("HERMES_HOME", home.path.to_str().unwrap()), ("HERMES_PRESENCE_FILE", pf.to_str().unwrap())]));
    let mut mgr = ActivityManager::new(cfg.clone(), None);
    let t0 = now_ms();
    fs::write(&pf, json!({"version":1,"source":"plugin","event":"pre_tool_call","activity":"tool","sessionId":"sess-1","toolName":"patch","startedAtMs":t0-5000,"updatedAtMs":t0-1000}).to_string()).unwrap();

    let active = mgr.collect(t0);
    assert_eq!(active.kind, ActivityKind::Writing);

    let idle = mgr.collect(t0 + 10 * 60 * 1000);
    assert_eq!(idle.kind, ActivityKind::Idle);
    assert_eq!(idle.last_activity.as_ref().unwrap().tool_label.as_deref(), Some("Editing file"));
    assert_eq!(idle.last_activity.as_ref().unwrap().tool_emoji.as_deref(), Some("🩹"));

    let mut restarted = ActivityManager::new(cfg, None);
    let idle_after = restarted.collect(t0 + 11 * 60 * 1000);
    assert_eq!(idle_after.last_activity.as_ref().unwrap().tool_label.as_deref(), Some("Editing file"));
}

// --- python-integrations.test.ts (2 tests) ---

fn find_python() -> Option<&'static str> {
    ["python", "python3"].into_iter().find(|cmd| {
        std::process::Command::new(cmd)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

#[test]
fn python_hermes_plugin_emits_sanitized_json() {
    let Some(py) = find_python() else { return };
    let home = TempDir::new("hermes-rpc-py");
    let plugin_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("integrations")
        .join("hermes-plugin")
        .join("__init__.py");
    let script = format!(
        r#"
import importlib.util
spec = importlib.util.spec_from_file_location("hermes_presence_plugin", r"{}")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
hooks = {{}}
class Ctx:
    def register_hook(self, name, fn):
        hooks[name] = fn
mod.register(Ctx())
hooks["on_session_start"](session_id="s1", platform="cli", model="gpt-5")
hooks["pre_tool_call"](session_id="s1", tool_name="terminal", args={{"command": "SECRET_TOKEN_123"}})
"#,
        plugin_path.display()
    );
    let out = std::process::Command::new(py)
        .args(["-c", &script])
        .env("HERMES_HOME", &home.path)
        .output()
        .unwrap();
    assert!(out.status.success(), "python failed: {}", String::from_utf8_lossy(&out.stderr));

    let raw = fs::read_to_string(home.path.join("presence").join("live-state.json")).unwrap();
    assert!(!raw.contains("SECRET_TOKEN_123"));
    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed["source"], "plugin");
    assert_eq!(parsed["activity"], "tool");
    assert_eq!(parsed["toolName"], "terminal");
    assert_eq!(parsed["model"], "gpt-5");
}

#[test]
fn python_gateway_hook_emits_sanitized_json() {
    let Some(py) = find_python() else { return };
    let home = TempDir::new("hermes-rpc-py");
    let hook_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("integrations")
        .join("gateway-hook")
        .join("handler.py");
    let script = format!(
        r#"
import importlib.util
spec = importlib.util.spec_from_file_location("hermes_presence_gw", r"{}")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
mod.handle("agent:step", {{
    "session_id": "gw-1",
    "platform": "telegram",
    "model": "claude-4",
    "provider": "anthropic",
    "tool_names": ["read_file"],
    "message": "PRIVATE_USER_PROMPT",
    "response": "PRIVATE_ASSISTANT_RESPONSE",
}})
"#,
        hook_path.display()
    );
    let out = std::process::Command::new(py)
        .args(["-c", &script])
        .env("HERMES_HOME", &home.path)
        .output()
        .unwrap();
    assert!(out.status.success(), "python failed: {}", String::from_utf8_lossy(&out.stderr));

    let raw = fs::read_to_string(home.path.join("presence").join("live-state.json")).unwrap();
    assert!(!raw.contains("PRIVATE_USER_PROMPT"));
    assert!(!raw.contains("PRIVATE_ASSISTANT_RESPONSE"));
    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed["source"], "gateway-hook");
    assert_eq!(parsed["activity"], "tool");
    assert_eq!(parsed["toolName"], "read_file");
}
