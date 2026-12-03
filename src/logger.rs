use crate::types::LogLevel;
use chrono::{SecondsFormat, Utc};
use serde_json::{Map, Value};

#[derive(Debug, Clone)]
pub struct Logger {
    level: LogLevel,
}

impl Default for Logger {
    fn default() -> Self {
        Self::new(LogLevel::Info)
    }
}

impl Logger {
    pub fn new(level: LogLevel) -> Self {
        Self { level }
    }

    pub fn debug(&self, message: &str, meta: Option<&Map<String, Value>>) {
        self.log(LogLevel::Debug, message, meta);
    }

    pub fn info(&self, message: &str, meta: Option<&Map<String, Value>>) {
        self.log(LogLevel::Info, message, meta);
    }

    pub fn warn(&self, message: &str, meta: Option<&Map<String, Value>>) {
        self.log(LogLevel::Warn, message, meta);
    }

    pub fn error(&self, message: &str, meta: Option<&Map<String, Value>>) {
        self.log(LogLevel::Error, message, meta);
    }

    fn log(&self, level: LogLevel, message: &str, meta: Option<&Map<String, Value>>) {
        if level < self.level {
            return;
        }
        let ts = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let prefix = format!("[{ts}] [{}]", level.as_upper());
        let suffix = match meta {
            Some(m) if !m.is_empty() => format!(" {}", Value::Object(m.clone())),
            _ => String::new(),
        };
        let line = format!("{prefix} {message}{suffix}");
        match level {
            LogLevel::Error | LogLevel::Warn => eprintln!("{line}"),
            LogLevel::Info | LogLevel::Debug => println!("{line}"),
        }
    }
}
