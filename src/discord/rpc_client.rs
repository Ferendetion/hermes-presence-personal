use crate::logger::Logger;
use crate::state::activity_manager::now_ms;
use crate::types::{AppConfig, DiscordPresencePayload};
use serde_json::{Map, Value, json};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::net::UnixStream;

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;

enum IpcTransport {
    #[cfg(windows)]
    Pipe(File),
    #[cfg(unix)]
    Unix(UnixStream),
}

impl IpcTransport {
    fn connect() -> Result<Self, String> {
        #[cfg(windows)]
        {
            for i in 0..10 {
                let path = format!(r"\\.\pipe\discord-ipc-{i}");
                if let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) {
                    return Ok(IpcTransport::Pipe(file));
                }
            }
            Err("Could not connect to Discord IPC pipe (discord-ipc-0..9)".to_string())
        }
        #[cfg(unix)]
        {
            let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
                .or_else(|_| std::env::var("TMPDIR"))
                .unwrap_or_else(|_| "/tmp".to_string());
            for i in 0..10 {
                let path = format!("{runtime_dir}/discord-ipc-{i}");
                if let Ok(stream) = UnixStream::connect(&path) {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                    return Ok(IpcTransport::Unix(stream));
                }
            }
            Err("Could not connect to Discord IPC socket".to_string())
        }
    }

    fn write_frame(&mut self, opcode: u32, payload: &Value) -> Result<(), String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let mut header = [0u8; 8];
        header[..4].copy_from_slice(&opcode.to_le_bytes());
        header[4..8].copy_from_slice(&(body.len() as u32).to_le_bytes());

        #[allow(clippy::infallible_destructuring_match)]
        let w: &mut dyn Write = match self {
            #[cfg(windows)]
            IpcTransport::Pipe(f) => f,
            #[cfg(unix)]
            IpcTransport::Unix(s) => s,
        };
        w.write_all(&header).map_err(|e| e.to_string())?;
        w.write_all(&body).map_err(|e| e.to_string())?;
        w.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn read_frame(&mut self) -> Result<(u32, Value), String> {
        let mut header = [0u8; 8];
        #[allow(clippy::infallible_destructuring_match)]
        let r: &mut dyn Read = match self {
            #[cfg(windows)]
            IpcTransport::Pipe(f) => f,
            #[cfg(unix)]
            IpcTransport::Unix(s) => s,
        };
        r.read_exact(&mut header).map_err(|e| e.to_string())?;
        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 4 * 1024 * 1024 {
            return Err(format!("IPC frame too large: {len} bytes"));
        }
        let mut buf = vec![0u8; len];
        r.read_exact(&mut buf).map_err(|e| e.to_string())?;
        let val: Value = serde_json::from_slice(&buf).map_err(|e| e.to_string())?;
        Ok((opcode, val))
    }
}

pub struct DiscordRpcManager {
    config: AppConfig,
    logger: Logger,
    transport: Option<IpcTransport>,
    connected: bool,
    stopped: bool,
    reconnect_attempt: u32,
    next_reconnect_at_ms: i64,
    last_sent_json: String,
    last_sent_at_ms: i64,
    nonce_counter: u64,
}

impl DiscordRpcManager {
    pub fn new(config: AppConfig, logger: Logger) -> Self {
        Self {
            config,
            logger,
            transport: None,
            connected: false,
            stopped: false,
            reconnect_attempt: 0,
            next_reconnect_at_ms: 0,
            last_sent_json: String::new(),
            last_sent_at_ms: 0,
            nonce_counter: 0,
        }
    }

    pub fn start(&mut self) {
        if self.config.dry_run {
            self.logger
                .info("Dry-run mode enabled: Discord RPC connection skipped", None);
            return;
        }
        self.connect();
    }

    pub fn maybe_reconnect(&mut self) {
        if self.stopped || self.connected || self.config.dry_run {
            return;
        }
        if self.next_reconnect_at_ms > 0 && now_ms() >= self.next_reconnect_at_ms {
            self.next_reconnect_at_ms = 0;
            self.connect();
        }
    }

    pub fn connect(&mut self) {
        if self.stopped || self.connected || self.config.dry_run {
            return;
        }
        match self.try_handshake() {
            Ok(username) => {
                self.connected = true;
                self.reconnect_attempt = 0;
                self.next_reconnect_at_ms = 0;
                let mut meta = Map::new();
                meta.insert("user".to_string(), Value::String(username));
                self.logger
                    .info("Connected to Discord Desktop RPC", Some(&meta));
            }
            Err(err) => {
                self.connected = false;
                self.transport = None;
                let mut meta = Map::new();
                meta.insert("error".to_string(), Value::String(err));
                self.logger
                    .warn("Discord RPC connection failed; will retry", Some(&meta));
                self.schedule_reconnect();
            }
        }
    }

    fn try_handshake(&mut self) -> Result<String, String> {
        let mut transport = IpcTransport::connect()?;
        transport.write_frame(
            OP_HANDSHAKE,
            &json!({
                "v": 1,
                "client_id": self.config.discord_client_id,
            }),
        )?;
        let (op, frame) = transport.read_frame()?;
        if op == OP_CLOSE {
            return Err(format!("Discord closed IPC during handshake: {frame}"));
        }
        let username = frame
            .get("data")
            .and_then(|d| d.get("user"))
            .and_then(|u| u.get("username"))
            .and_then(|n| n.as_str())
            .unwrap_or("unknown")
            .to_string();
        self.transport = Some(transport);
        Ok(username)
    }

    fn schedule_reconnect(&mut self) {
        if self.stopped || self.next_reconnect_at_ms > 0 || self.config.dry_run {
            return;
        }
        let base_ms: i64 = 5000;
        let max_ms: i64 = 60_000;
        let exp = self.reconnect_attempt.min(4);
        let delay_ms = max_ms.min(base_ms * (1_i64 << exp));
        self.reconnect_attempt += 1;
        self.next_reconnect_at_ms = now_ms() + delay_ms;

        let mut meta = Map::new();
        meta.insert("delayMs".to_string(), Value::from(delay_ms));
        meta.insert("attempt".to_string(), Value::from(self.reconnect_attempt));
        self.logger
            .debug("Scheduling Discord RPC reconnect", Some(&meta));
    }

    fn next_nonce(&mut self) -> String {
        self.nonce_counter += 1;
        format!("hermes-{}-{}", std::process::id(), self.nonce_counter)
    }

    pub fn update_presence(&mut self, payload: &DiscordPresencePayload, now: i64) -> bool {
        let serialized = serde_json::to_string(payload).unwrap_or_default();
        let changed = serialized != self.last_sent_json;
        let elapsed_since_last = now - self.last_sent_at_ms;

        if !changed && elapsed_since_last < 60_000 {
            return false;
        }
        if self.last_sent_at_ms > 0
            && elapsed_since_last < (self.config.rpc_min_update_interval_ms as i64)
        {
            return false;
        }

        if self.config.dry_run {
            self.last_sent_json = serialized;
            self.last_sent_at_ms = now;
            if let Ok(Value::Object(meta)) = serde_json::to_value(payload) {
                self.logger.info("Dry-run presence payload", Some(&meta));
            }
            return true;
        }

        if !self.connected {
            return false;
        }

        let mut activity = Map::new();
        activity.insert("details".to_string(), Value::String(payload.details.clone()));
        activity.insert("state".to_string(), Value::String(payload.state.clone()));

        if let Some(ts) = payload.start_timestamp {
            let start_sec = if ts > 1_000_000_000_000 {
                (ts as f64 / 1000.0).round() as i64
            } else {
                ts
            };
            activity.insert("timestamps".to_string(), json!({ "start": start_sec }));
        }

        let mut assets = Map::new();
        if let Some(ref k) = payload.large_image_key {
            assets.insert("large_image".to_string(), Value::String(k.clone()));
        }
        if let Some(ref t) = payload.large_image_text {
            assets.insert("large_text".to_string(), Value::String(t.clone()));
        }
        if let Some(ref k) = payload.small_image_key {
            assets.insert("small_image".to_string(), Value::String(k.clone()));
        }
        if let Some(ref t) = payload.small_image_text {
            assets.insert("small_text".to_string(), Value::String(t.clone()));
        }
        if !assets.is_empty() {
            activity.insert("assets".to_string(), Value::Object(assets));
        }

        if let Some(ref buttons) = payload.buttons {
            if !buttons.is_empty() {
                if let Ok(v) = serde_json::to_value(buttons) {
                    activity.insert("buttons".to_string(), v);
                }
            }
        }

        let nonce = self.next_nonce();
        let frame = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": Value::Object(activity),
            },
            "nonce": nonce,
        });

        let res = match self.transport.as_mut() {
            Some(t) => t.write_frame(OP_FRAME, &frame).and_then(|_| t.read_frame()),
            None => Err("IPC transport not connected".to_string()),
        };

        match res {
            Ok(_) => {
                self.last_sent_json = serialized;
                self.last_sent_at_ms = now;
                let mut meta = Map::new();
                meta.insert("details".to_string(), Value::String(payload.details.clone()));
                meta.insert("state".to_string(), Value::String(payload.state.clone()));
                self.logger.debug("Updated Discord presence", Some(&meta));
                true
            }
            Err(err) => {
                let mut meta = Map::new();
                meta.insert("error".to_string(), Value::String(err));
                self.logger
                    .warn("Failed to set Discord activity", Some(&meta));
                self.handle_disconnect();
                false
            }
        }
    }

    fn handle_disconnect(&mut self) {
        if self.connected {
            self.logger
                .warn("Disconnected from Discord Desktop RPC", None);
        }
        self.connected = false;
        self.transport = None;
        self.schedule_reconnect();
    }

    pub fn clear_presence(&mut self) {
        self.last_sent_json.clear();
        self.last_sent_at_ms = 0;
        if self.config.dry_run || !self.connected {
            return;
        }
        let nonce = self.next_nonce();
        let frame = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": Value::Null,
            },
            "nonce": nonce,
        });
        let res = match self.transport.as_mut() {
            Some(t) => t.write_frame(OP_FRAME, &frame).and_then(|_| t.read_frame()),
            None => return,
        };
        match res {
            Ok(_) => self.logger.debug("Cleared Discord presence", None),
            Err(err) => {
                let mut meta = Map::new();
                meta.insert("error".to_string(), Value::String(err));
                self.logger
                    .warn("Failed to clear Discord activity", Some(&meta));
            }
        }
    }

    pub fn disconnect(&mut self) {
        self.next_reconnect_at_ms = 0;
        if self.connected {
            self.clear_presence();
        }
        self.transport = None;
        self.connected = false;
    }

    pub fn stop(&mut self) {
        self.stopped = true;
        self.disconnect();
    }
}
