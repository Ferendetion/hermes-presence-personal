use crate::logger::Logger;
use crate::types::LiveFeedState;
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;

pub fn read_live_feed(
    file_path: &str,
    ttl_seconds: u64,
    now_ms: i64,
    logger: Option<&Logger>,
) -> Option<LiveFeedState> {
    let path = Path::new(file_path);
    if !path.exists() {
        return None;
    }
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            if let Some(log) = logger {
                let mut meta = Map::new();
                meta.insert("error".to_string(), Value::String(err.to_string()));
                log.debug("Failed to read live presence feed", Some(&meta));
            }
            return None;
        }
    };
    if raw.trim().is_empty() {
        return None;
    }
    let parsed: LiveFeedState = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(err) => {
            if let Some(log) = logger {
                let mut meta = Map::new();
                meta.insert("error".to_string(), Value::String(err.to_string()));
                log.debug("Failed to read live presence feed", Some(&meta));
            }
            return None;
        }
    };
    if now_ms - parsed.updated_at_ms > (ttl_seconds as i64) * 1000 {
        return None;
    }
    Some(parsed)
}

pub fn read_best_live_feed(
    hermes_home: &str,
    primary_file: &str,
    ttl_seconds: u64,
    now_ms: i64,
    logger: Option<&Logger>,
) -> Option<LiveFeedState> {
    let mut best = read_live_feed(primary_file, ttl_seconds, now_ms, logger);

    let profiles_dir = Path::new(hermes_home).join("profiles");
    if let Ok(entries) = fs::read_dir(&profiles_dir) {
        for entry in entries.flatten() {
            if !entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                continue;
            }
            let candidate = entry.path().join("presence").join("live-state.json");
            if let Some(cand_str) = candidate.to_str() {
                if cand_str == primary_file {
                    continue;
                }
                if let Some(feed) = read_live_feed(cand_str, ttl_seconds, now_ms, logger) {
                    let take = match best {
                        None => true,
                        Some(ref cur) => feed.updated_at_ms > cur.updated_at_ms,
                    };
                    if take {
                        best = Some(feed);
                    }
                }
            }
        }
    }

    best
}
