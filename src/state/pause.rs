use chrono::{SecondsFormat, Utc};
use std::fs;
use std::path::{Path, PathBuf};

pub fn pause_file(presence_file: &str) -> PathBuf {
    Path::new(presence_file)
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("paused")
}

pub fn is_paused(presence_file: &str) -> bool {
    pause_file(presence_file).exists()
}

pub fn set_paused(presence_file: &str, paused: bool) -> std::io::Result<()> {
    let file = pause_file(presence_file);
    if paused {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let ts = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        fs::write(&file, ts)?;
        return Ok(());
    }
    if let Err(e) = fs::remove_file(&file) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e);
        }
    }
    Ok(())
}
