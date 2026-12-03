use crate::logger::Logger;
use crate::types::SqliteSessionRecord;
use rusqlite::{Connection, OpenFlags, types::ValueRef};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ProfileDbTarget {
    pub profile_name: String,
    pub db_path: String,
}

pub fn discover_profile_databases(
    hermes_home: &str,
    include_profiles: &[String],
    excluded_profiles: &[String],
) -> Vec<ProfileDbTarget> {
    let mut targets = Vec::new();
    let default_db = Path::new(hermes_home).join("state.db");
    if default_db.exists() {
        targets.push(ProfileDbTarget {
            profile_name: "default".to_string(),
            db_path: default_db.to_string_lossy().into_owned(),
        });
    }

    let profiles_dir = Path::new(hermes_home).join("profiles");
    if profiles_dir.exists() {
        if let Ok(entries) = fs::read_dir(&profiles_dir) {
            for entry in entries.flatten() {
                if !entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                    continue;
                }
                let db_path = entry.path().join("state.db");
                if db_path.exists() {
                    if let Some(name) = entry.file_name().to_str() {
                        targets.push(ProfileDbTarget {
                            profile_name: name.to_string(),
                            db_path: db_path.to_string_lossy().into_owned(),
                        });
                    }
                }
            }
        }
    }

    let include_set: HashSet<String> = include_profiles.iter().map(|p| p.to_lowercase()).collect();
    let exclude_set: HashSet<String> = excluded_profiles.iter().map(|p| p.to_lowercase()).collect();

    targets
        .into_iter()
        .filter(|t| {
            let key = t.profile_name.to_lowercase();
            if !include_set.is_empty() && !include_set.contains(&key) {
                return false;
            }
            if exclude_set.contains(&key) {
                return false;
            }
            true
        })
        .collect()
}

fn get_table_columns(db: &Connection, table_name: &str) -> HashSet<String> {
    let mut cols = HashSet::new();
    let Ok(mut stmt) = db.prepare(&format!("PRAGMA table_info({table_name})")) else {
        return cols;
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(1)) else {
        return cols;
    };
    for col in rows.flatten() {
        cols.insert(col);
    }
    cols
}

fn parse_session_effort(model_config: Option<&str>) -> Option<String> {
    let raw_str = model_config?.trim();
    if raw_str.is_empty() {
        return None;
    }
    let parsed: Value = serde_json::from_str(raw_str).ok()?;
    let obj = parsed.as_object()?;
    let reasoning = obj.get("reasoning_config").and_then(|v| v.as_object());
    if let Some(r) = reasoning {
        if r.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
            return None;
        }
    }
    let raw = reasoning
        .and_then(|r| r.get("effort").or_else(|| r.get("level")))
        .or_else(|| obj.get("reasoning_effort"))
        .and_then(|v| v.as_str())?;
    let cleaned = raw.trim().to_lowercase();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn value_to_ms(val: ValueRef<'_>, fallback_ms: i64) -> i64 {
    let num = match val {
        ValueRef::Real(f) if f.is_finite() && f > 0.0 => Some(f),
        ValueRef::Integer(i) if i > 0 => Some(i as f64),
        _ => None,
    };
    match num {
        Some(n) if n > 1e12 => n as i64,
        Some(n) => (n * 1000.0).round() as i64,
        None => fallback_ms,
    }
}

fn opt_non_empty_string(val: ValueRef<'_>) -> Option<String> {
    match val {
        ValueRef::Text(bytes) => {
            let s = String::from_utf8_lossy(bytes);
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        _ => None,
    }
}

fn val_to_id_string(val: ValueRef<'_>) -> String {
    match val {
        ValueRef::Text(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => f.to_string(),
        _ => String::new(),
    }
}

fn val_to_i64(val: ValueRef<'_>) -> i64 {
    match val {
        ValueRef::Integer(i) => i,
        ValueRef::Real(f) if f.is_finite() => f as i64,
        _ => 0,
    }
}

pub fn query_profile_database(
    target: &ProfileDbTarget,
    stale_session_seconds: u64,
    now_ms: i64,
    logger: Option<&Logger>,
) -> Vec<SqliteSessionRecord> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = match Connection::open_with_flags(&target.db_path, flags) {
        Ok(c) => c,
        Err(err) => {
            if let Some(log) = logger {
                let mut meta = Map::new();
                meta.insert("dbPath".to_string(), Value::String(target.db_path.clone()));
                meta.insert("error".to_string(), Value::String(err.to_string()));
                log.debug("SQLite read-only scan failed", Some(&meta));
            }
            return Vec::new();
        }
    };

    let session_cols = get_table_columns(&db, "sessions");
    if !session_cols.contains("id") || !session_cols.contains("started_at") {
        return Vec::new();
    }

    let select_cols = [
        "id",
        if session_cols.contains("source") {
            "source"
        } else {
            "'unknown' AS source"
        },
        if session_cols.contains("model") {
            "model"
        } else {
            "NULL AS model"
        },
        if session_cols.contains("billing_provider") {
            "billing_provider"
        } else {
            "NULL AS billing_provider"
        },
        if session_cols.contains("profile_name") {
            "profile_name"
        } else {
            "NULL AS profile_name"
        },
        if session_cols.contains("title") {
            "title"
        } else {
            "NULL AS title"
        },
        if session_cols.contains("git_branch") {
            "git_branch"
        } else {
            "NULL AS git_branch"
        },
        "started_at",
        if session_cols.contains("last_activity_at") {
            "last_activity_at"
        } else {
            "NULL AS last_activity_at"
        },
        if session_cols.contains("input_tokens") {
            "input_tokens"
        } else {
            "0 AS input_tokens"
        },
        if session_cols.contains("output_tokens") {
            "output_tokens"
        } else {
            "0 AS output_tokens"
        },
        if session_cols.contains("model_config") {
            "model_config"
        } else {
            "NULL AS model_config"
        },
    ];

    let cutoff_epoch_sec = (now_ms as f64 - (stale_session_seconds as f64) * 1000.0) / 1000.0;
    let activity_expr = if session_cols.contains("last_activity_at") {
        "COALESCE(last_activity_at, started_at)"
    } else {
        "started_at"
    };
    let where_ended = if session_cols.contains("ended_at") {
        "ended_at IS NULL AND "
    } else {
        ""
    };

    let sql = format!(
        "SELECT {} FROM sessions WHERE {where_ended}{activity_expr} >= ? ORDER BY {activity_expr} DESC LIMIT 10",
        select_cols.join(", ")
    );

    let mut stmt = match db.prepare(&sql) {
        Ok(s) => s,
        Err(err) => {
            if let Some(log) = logger {
                let mut meta = Map::new();
                meta.insert("dbPath".to_string(), Value::String(target.db_path.clone()));
                meta.insert("error".to_string(), Value::String(err.to_string()));
                log.debug("SQLite read-only scan failed", Some(&meta));
            }
            return Vec::new();
        }
    };

    let msg_cols = get_table_columns(&db, "messages");
    let can_query_messages = msg_cols.contains("session_id") && msg_cols.contains("role");

    let rows_iter = match stmt.query_map([cutoff_epoch_sec], |row| {
        let id = val_to_id_string(row.get_ref(0)?);
        let source = match row.get_ref(1)? {
            ValueRef::Text(b) => String::from_utf8_lossy(b).into_owned(),
            _ => "unknown".to_string(),
        };
        let model = opt_non_empty_string(row.get_ref(2)?);
        let provider = opt_non_empty_string(row.get_ref(3)?);
        let db_profile =
            opt_non_empty_string(row.get_ref(4)?).unwrap_or_else(|| target.profile_name.clone());
        let title = opt_non_empty_string(row.get_ref(5)?);
        let git_branch = opt_non_empty_string(row.get_ref(6)?);
        let started_at_ms = value_to_ms(row.get_ref(7)?, now_ms);
        let last_activity_at_ms = match row.get_ref(8)? {
            ValueRef::Null => started_at_ms,
            other => value_to_ms(other, started_at_ms),
        };
        let input_tokens = val_to_i64(row.get_ref(9)?);
        let output_tokens = val_to_i64(row.get_ref(10)?);
        let model_config_str = match row.get_ref(11)? {
            ValueRef::Text(b) => Some(String::from_utf8_lossy(b).into_owned()),
            _ => None,
        };
        let effort = parse_session_effort(model_config_str.as_deref());

        Ok(SqliteSessionRecord {
            id,
            source,
            model,
            provider,
            profile_name: db_profile,
            title,
            git_branch,
            started_at_ms,
            last_activity_at_ms,
            input_tokens,
            output_tokens,
            latest_tool_name: None,
            latest_role: None,
            effort,
        })
    }) {
        Ok(it) => it,
        Err(_) => return Vec::new(),
    };

    let mut records: Vec<SqliteSessionRecord> = rows_iter.flatten().collect();

    if can_query_messages {
        let tool_col = if msg_cols.contains("tool_name") {
            "tool_name"
        } else {
            "NULL AS tool_name"
        };
        let order_col = if msg_cols.contains("timestamp") {
            "timestamp"
        } else {
            "id"
        };
        let msg_sql = format!(
            "SELECT role, {tool_col} FROM messages WHERE session_id = ? ORDER BY {order_col} DESC LIMIT 1"
        );
        if let Ok(mut msg_stmt) = db.prepare(&msg_sql) {
            for rec in &mut records {
                if let Ok(mut mrows) = msg_stmt.query([rec.id.as_str()]) {
                    if let Ok(Some(mrow)) = mrows.next() {
                        rec.latest_role = match mrow.get_ref(0) {
                            Ok(ValueRef::Text(b)) => Some(String::from_utf8_lossy(b).into_owned()),
                            _ => None,
                        };
                        rec.latest_tool_name = match mrow.get_ref(1) {
                            Ok(ValueRef::Text(b)) => Some(String::from_utf8_lossy(b).into_owned()),
                            _ => None,
                        };
                    }
                }
            }
        }
    }

    records
}

pub fn scan_all_profile_databases(
    hermes_home: &str,
    include_profiles: &[String],
    excluded_profiles: &[String],
    stale_session_seconds: u64,
    now_ms: i64,
    logger: Option<&Logger>,
) -> Vec<SqliteSessionRecord> {
    let targets = discover_profile_databases(hermes_home, include_profiles, excluded_profiles);
    let mut all_sessions = Vec::new();
    for target in &targets {
        all_sessions.extend(query_profile_database(
            target,
            stale_session_seconds,
            now_ms,
            logger,
        ));
    }
    all_sessions.sort_by_key(|a| std::cmp::Reverse(a.last_activity_at_ms));
    all_sessions
}
