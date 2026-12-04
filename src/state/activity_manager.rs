use crate::hermes::effort::{EffortSource, read_effort};
use crate::hermes::live_feed::read_best_live_feed;
use crate::hermes::sqlite_monitor::scan_all_profile_databases;
use crate::hermes::tool_classifier::classify_tool;
use crate::logger::Logger;
use crate::types::{
    ActivityKind, ActivitySnapshot, AppConfig, LastActivity, SqliteSessionRecord,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn write_json_atomic<T: Serialize>(file_path: &Path, data: &T) {
    if let Some(parent) = file_path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let tmp = PathBuf::from(format!("{}.tmp", file_path.display()));
    if let Ok(json) = serde_json::to_string(data) {
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, file_path);
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnchorFile {
    started_at_ms: i64,
}

fn apply_privacy(mut snapshot: ActivitySnapshot, config: &AppConfig) -> ActivitySnapshot {
    let p = &config.privacy;
    if p.stealth_mode {
        snapshot.profile_name = "default".to_string();
        snapshot.platform = None;
        snapshot.model = None;
        snapshot.provider = None;
        snapshot.tool_name = None;
        snapshot.tool_label = if snapshot.kind == ActivityKind::Idle {
            None
        } else {
            Some("Working on a task".to_string())
        };
        snapshot.tool_emoji = Some(if snapshot.kind == ActivityKind::Idle {
            "💤".to_string()
        } else {
            "🤖".to_string()
        });
        snapshot.session_title = None;
        snapshot.git_branch = None;
        snapshot.input_tokens = None;
        snapshot.output_tokens = None;
        snapshot.last_activity = snapshot.last_activity.map(|la| LastActivity {
            kind: la.kind,
            tool_label: Some("Working on a task".to_string()),
            tool_emoji: Some("🤖".to_string()),
            model: None,
            provider: None,
        });
        return snapshot;
    }

    if p.hide_session_title {
        snapshot.session_title = None;
    }
    if p.hide_model {
        snapshot.model = None;
        snapshot.provider = None;
    }
    if p.hide_tool {
        snapshot.tool_name = None;
        snapshot.tool_label = None;
        snapshot.tool_emoji = None;
    }
    if p.hide_git_branch {
        snapshot.git_branch = None;
    }
    if p.hide_tokens {
        snapshot.input_tokens = None;
        snapshot.output_tokens = None;
    }
    if p.hide_tool || p.hide_model {
        if let Some(ref mut la) = snapshot.last_activity {
            if p.hide_tool {
                la.tool_label = None;
                la.tool_emoji = None;
            }
            if p.hide_model {
                la.model = None;
                la.provider = None;
            }
        }
    }
    snapshot
}

fn infer_kind_from_sqlite(session: &SqliteSessionRecord, now: i64) -> ActivityKind {
    let age_ms = now - session.last_activity_at_ms;
    if age_ms > 120_000 {
        return ActivityKind::Idle;
    }
    if let Some(ref tool) = session.latest_tool_name {
        return classify_tool(Some(tool)).kind;
    }
    match session.latest_role.as_deref() {
        Some("user") => ActivityKind::Thinking,
        Some("assistant") => {
            if age_ms < 15_000 {
                ActivityKind::Thinking
            } else {
                ActivityKind::Idle
            }
        }
        _ => ActivityKind::Thinking,
    }
}

pub struct ActivityManager {
    config: AppConfig,
    logger: Option<Logger>,
    anchor_started_at_ms: Option<i64>,
    anchor_file: PathBuf,
    last_activity_file: PathBuf,
    last_activity: Option<LastActivity>,
    effort_cache: Option<String>,
    effort_cache_at_ms: i64,
    reopened_at_ms: Option<i64>,
}

impl ActivityManager {
    pub fn new(config: AppConfig, logger: Option<Logger>) -> Self {
        let base_dir = Path::new(&config.presence_file)
            .parent()
            .unwrap_or_else(|| Path::new("."));
        let anchor_file = base_dir.join("anchor.json");
        let last_activity_file = base_dir.join("last-activity.json");
        let anchor_started_at_ms = Self::read_persisted_anchor(&anchor_file);
        let last_activity = Self::read_persisted_last_activity(&last_activity_file);
        Self {
            config,
            logger,
            anchor_started_at_ms,
            anchor_file,
            last_activity_file,
            last_activity,
            effort_cache: None,
            effort_cache_at_ms: 0,
            reopened_at_ms: None,
        }
    }

    pub fn reset_session_anchor(&mut self, reopened_at_ms: Option<i64>) {
        self.anchor_started_at_ms = None;
        self.reopened_at_ms = reopened_at_ms;
        let _ = fs::remove_file(&self.anchor_file);
    }

    fn read_persisted_last_activity(path: &Path) -> Option<LastActivity> {
        let raw = fs::read_to_string(path).ok()?;
        let val: Value = serde_json::from_str(&raw).ok()?;
        let obj = val.as_object()?;
        let kind: ActivityKind = serde_json::from_value(obj.get("kind")?.clone()).ok()?;
        Some(LastActivity {
            kind,
            tool_label: obj
                .get("toolLabel")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            tool_emoji: obj
                .get("toolEmoji")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            model: obj
                .get("model")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            provider: obj
                .get("provider")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
        })
    }

    fn remember_activity(
        &mut self,
        kind: ActivityKind,
        tool_label: Option<&str>,
        tool_emoji: Option<&str>,
        model: Option<&str>,
        provider: Option<&str>,
    ) -> LastActivity {
        if kind == ActivityKind::Idle {
            return self.last_activity.clone().unwrap_or(LastActivity {
                kind,
                tool_label: tool_label.map(str::to_string),
                tool_emoji: tool_emoji.map(str::to_string),
                model: model.map(str::to_string),
                provider: provider.map(str::to_string),
            });
        }

        let next_model = model
            .map(str::to_string)
            .or_else(|| self.last_activity.as_ref().and_then(|p| p.model.clone()));
        let next_provider = provider
            .map(str::to_string)
            .or_else(|| self.last_activity.as_ref().and_then(|p| p.provider.clone()));

        let next = LastActivity {
            kind,
            tool_label: tool_label.map(str::to_string),
            tool_emoji: tool_emoji.map(str::to_string),
            model: next_model,
            provider: next_provider,
        };

        if self.last_activity.as_ref() == Some(&next) {
            return next;
        }

        self.last_activity = Some(next.clone());
        write_json_atomic(&self.last_activity_file, &next);
        next
    }

    fn read_persisted_anchor(path: &Path) -> Option<i64> {
        let raw = fs::read_to_string(path).ok()?;
        let parsed: AnchorFile = serde_json::from_str(&raw).ok()?;
        Some(parsed.started_at_ms)
    }

    fn persist_anchor(&self, started_at_ms: i64) {
        write_json_atomic(&self.anchor_file, &AnchorFile { started_at_ms });
    }

    fn resolve_steady_start_ms(&mut self, candidate_ms: Option<i64>, now: i64) -> i64 {
        if self.anchor_started_at_ms.is_none() {
            let chosen = candidate_ms.unwrap_or(now);
            self.anchor_started_at_ms = Some(chosen);
            self.persist_anchor(chosen);
        }
        self.anchor_started_at_ms.unwrap()
    }

    fn apply_anchor(&mut self, candidate_ms: Option<i64>, now: i64) -> i64 {
        if let Some(cand) = candidate_ms {
            if cand <= now + 60_000 {
                let should_adopt = match self.anchor_started_at_ms {
                    None => true,
                    Some(cur) => cand < cur,
                };
                if should_adopt {
                    self.anchor_started_at_ms = Some(cand);
                    self.persist_anchor(cand);
                }
                return self.anchor_started_at_ms.unwrap();
            }
        }
        self.resolve_steady_start_ms(None, now)
    }

    fn effort_level(&mut self) -> Option<String> {
        let now = now_ms();
        if self.effort_cache.is_some() && now - self.effort_cache_at_ms < 5000 {
            return self.effort_cache.clone();
        }
        let env_map: HashMap<String, String> = env::vars().collect();
        let info = read_effort(&self.config.hermes_home, &env_map);
        self.effort_cache = info.level.clone();
        self.effort_cache_at_ms = now;
        if info.source == EffortSource::None {
            if let Some(ref log) = self.logger {
                log.debug("No reasoning effort found in Hermes config", None);
            }
        }
        self.effort_cache.clone()
    }

    pub fn collect(&mut self, now: i64) -> ActivitySnapshot {
        let live = read_best_live_feed(
            &self.config.hermes_home,
            &self.config.presence_file,
            self.config.live_feed_ttl_seconds,
            now,
            self.logger.as_ref(),
        )
        .filter(|l| {
            self.reopened_at_ms
                .map(|min_ts| l.updated_at_ms >= min_ts)
                .unwrap_or(true)
        });

        let sqlite_sessions = scan_all_profile_databases(
            &self.config.hermes_home,
            &self.config.include_profiles,
            &self.config.excluded_profiles,
            self.config.stale_session_seconds,
            now,
            self.logger.as_ref(),
        );

        let matching_sqlite = if let Some(ref l) = live {
            if let Some(ref sid) = l.session_id {
                sqlite_sessions
                    .iter()
                    .find(|s| &s.id == sid)
                    .or_else(|| sqlite_sessions.first())
                    .cloned()
            } else {
                sqlite_sessions.first().cloned()
            }
        } else {
            sqlite_sessions.first().cloned()
        };

        if let Some(ref live) = live {
            let live_profile = live.profile_name.as_deref().unwrap_or("default");
            let profile_allowed = self.config.include_profiles.is_empty()
                || self
                    .config
                    .include_profiles
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(live_profile));
            let profile_excluded = self
                .config
                .excluded_profiles
                .iter()
                .any(|p| p.eq_ignore_ascii_case(live_profile));

            if profile_allowed && !profile_excluded {
                let tool_meta = live
                    .tool_name
                    .as_deref()
                    .map(|t| classify_tool(Some(t)));
                let kind = if live.activity == ActivityKind::Tool {
                    tool_meta
                        .as_ref()
                        .map(|m| m.kind)
                        .unwrap_or(live.activity)
                } else {
                    live.activity
                };

                let model = live
                    .model
                    .clone()
                    .or_else(|| matching_sqlite.as_ref().and_then(|s| s.model.clone()));
                let provider = live
                    .provider
                    .clone()
                    .or_else(|| matching_sqlite.as_ref().and_then(|s| s.provider.clone()));
                let tool_label = tool_meta.as_ref().map(|m| m.label.clone());
                let tool_emoji = tool_meta.as_ref().map(|m| m.emoji.clone());
                let started_at_ms = Some(self.apply_anchor(
                    live.started_at_ms
                        .or_else(|| matching_sqlite.as_ref().map(|s| s.started_at_ms)),
                    now,
                ));
                let effort = matching_sqlite
                    .as_ref()
                    .and_then(|s| s.effort.clone())
                    .or_else(|| self.effort_level());

                let remembered = self.remember_activity(
                    kind,
                    tool_label.as_deref(),
                    tool_emoji.as_deref(),
                    model.as_deref(),
                    provider.as_deref(),
                );

                let snapshot = ActivitySnapshot {
                    kind,
                    profile_name: live
                        .profile_name
                        .clone()
                        .or_else(|| matching_sqlite.as_ref().map(|s| s.profile_name.clone()))
                        .unwrap_or_else(|| "default".to_string()),
                    platform: live
                        .platform
                        .clone()
                        .or_else(|| matching_sqlite.as_ref().map(|s| s.source.clone())),
                    model,
                    provider,
                    tool_name: live.tool_name.clone(),
                    tool_label,
                    tool_emoji,
                    session_title: matching_sqlite.as_ref().and_then(|s| s.title.clone()),
                    git_branch: matching_sqlite.as_ref().and_then(|s| s.git_branch.clone()),
                    input_tokens: matching_sqlite.as_ref().map(|s| s.input_tokens),
                    output_tokens: matching_sqlite.as_ref().map(|s| s.output_tokens),
                    active_session_count: sqlite_sessions.len().max(1),
                    started_at_ms,
                    last_activity_at_ms: Some(live.updated_at_ms),
                    is_live: true,
                    effort,
                    last_activity: Some(remembered),
                };
                return apply_privacy(snapshot, &self.config);
            }
        }

        if let Some(ref sql) = matching_sqlite {
            let stale_after_reopen = self
                .reopened_at_ms
                .map(|min_ts| sql.last_activity_at_ms < min_ts)
                .unwrap_or(false);
            let kind = if stale_after_reopen {
                ActivityKind::Idle
            } else {
                infer_kind_from_sqlite(sql, now)
            };
            let tool_meta = sql
                .latest_tool_name
                .as_deref()
                .map(|t| classify_tool(Some(t)));
            let tool_label = tool_meta.as_ref().map(|m| m.label.clone());
            let tool_emoji = tool_meta.as_ref().map(|m| m.emoji.clone());
            let started_at_ms = Some(self.resolve_steady_start_ms(None, now));
            let effort = sql.effort.clone().or_else(|| self.effort_level());

            let remembered = self.remember_activity(
                kind,
                tool_label.as_deref(),
                tool_emoji.as_deref(),
                sql.model.as_deref(),
                sql.provider.as_deref(),
            );

            let snapshot = ActivitySnapshot {
                kind,
                profile_name: sql.profile_name.clone(),
                platform: Some(sql.source.clone()),
                model: sql.model.clone(),
                provider: sql.provider.clone(),
                tool_name: sql.latest_tool_name.clone(),
                tool_label,
                tool_emoji,
                session_title: sql.title.clone(),
                git_branch: sql.git_branch.clone(),
                input_tokens: Some(sql.input_tokens),
                output_tokens: Some(sql.output_tokens),
                active_session_count: sqlite_sessions.len(),
                started_at_ms,
                last_activity_at_ms: Some(sql.last_activity_at_ms),
                is_live: false,
                effort,
                last_activity: Some(remembered),
            };
            return apply_privacy(snapshot, &self.config);
        }

        let started_at_ms = Some(self.resolve_steady_start_ms(None, now));
        let snapshot = ActivitySnapshot {
            kind: ActivityKind::Idle,
            profile_name: "default".to_string(),
            platform: None,
            model: None,
            provider: None,
            tool_name: None,
            tool_label: None,
            tool_emoji: Some("💤".to_string()),
            session_title: None,
            git_branch: None,
            input_tokens: None,
            output_tokens: None,
            active_session_count: 0,
            started_at_ms,
            last_activity_at_ms: None,
            is_live: false,
            effort: None,
            last_activity: self.last_activity.clone(),
        };
        apply_privacy(snapshot, &self.config)
    }
}
