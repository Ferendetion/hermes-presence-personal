use hermes_presence_personal::config::{
    load_config, load_process_env_with_dotenv, parse_cli_args, validate_config,
};
use hermes_presence_personal::discord::presence_mapper::map_snapshot_to_presence;
use hermes_presence_personal::discord::rpc_client::DiscordRpcManager;
use hermes_presence_personal::logger::Logger;
use hermes_presence_personal::state::activity_manager::{ActivityManager, now_ms};
use hermes_presence_personal::state::pause::{is_paused, set_paused};
use serde_json::{Map, Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[cfg(windows)]
fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;

    extern "system" {
        fn OpenProcess(desired_access: u32, inherit_handles: i32, process_id: u32) -> isize;
        fn GetExitCodeProcess(process: isize, exit_code: *mut u32) -> i32;
        fn CloseHandle(object: isize) -> i32;
    }

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle == 0 {
            return false;
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == STILL_ACTIVE
    }
}

#[cfg(unix)]
fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    unsafe { kill(pid as i32, 0) == 0 }
}

struct InstanceLock {
    acquired: bool,
    lock_path: Option<PathBuf>,
}

impl InstanceLock {
    fn release(&mut self) {
        if let Some(ref path) = self.lock_path {
            let _ = fs::remove_file(path);
        }
        self.lock_path = None;
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        self.release();
    }
}

fn enforce_single_instance(presence_file: &str) -> InstanceLock {
    let dir = Path::new(presence_file)
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let lock_path = dir.join("companion.lock");
    let pid_path = dir.join("companion.pid");

    if fs::create_dir_all(dir).is_err() {
        return InstanceLock {
            acquired: true,
            lock_path: None,
        };
    }

    let my_pid = std::process::id();
    for _ in 0..2 {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(mut file) => {
                let payload = json!({ "pid": my_pid, "startedAtMs": now_ms() }).to_string();
                let _ = file.write_all(payload.as_bytes());
                let _ = fs::write(&pid_path, my_pid.to_string());
                return InstanceLock {
                    acquired: true,
                    lock_path: Some(lock_path),
                };
            }
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                return InstanceLock {
                    acquired: true,
                    lock_path: None,
                };
            }
            Err(_) => {
                let holder: u32 = fs::read_to_string(&lock_path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .and_then(|v| v.get("pid").and_then(|p| p.as_u64()))
                    .map(|p| p as u32)
                    .unwrap_or(0);
                if holder != 0 && holder != my_pid && is_pid_alive(holder) {
                    return InstanceLock {
                        acquired: false,
                        lock_path: None,
                    };
                }
                let _ = fs::remove_file(&lock_path);
            }
        }
    }

    InstanceLock {
        acquired: false,
        lock_path: None,
    }
}

fn print_help() {
    println!(
        r#"
hermes-presence-personal - Discord Rich Presence companion for Hermes Agent

Usage:
  npm start -- [options]
  node dist/index.js [options]

Options:
  --client-id <id>       Discord Application Client ID
  --hermes-home <path>   Hermes home directory (default: %LOCALAPPDATA%\hermes)
  --env <path>           Path to custom .env file
  --poll-interval <ms>   Polling interval in milliseconds (min 500, default 2000)
  --profile <name>       Only display activity from the specified Hermes profile
  --stealth              Enable full stealth privacy mode
  --dry-run, -n          Simulate activity & presence without connecting to Discord
  --verbose, -v          Enable debug logging
  --help, -h             Show this help message

Commands:
  pause                  Hide the Discord activity and keep the companion running
  resume                 Show the activity again
  status                 Print whether presence is paused
"#
    );
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let cli = parse_cli_args(&argv);
    if cli.help {
        print_help();
        std::process::exit(0);
    }

    let env_map = load_process_env_with_dotenv(&argv);
    let config = load_config(&argv, &env_map);
    let logger = Logger::new(config.log_level);

    if let Some(command) = argv
        .iter()
        .find(|arg| matches!(arg.as_str(), "pause" | "resume" | "status"))
    {
        match command.as_str() {
            "pause" => {
                let _ = set_paused(&config.presence_file, true);
                logger.info(
                    "Presence paused — activity will be hidden within a few seconds.",
                    None,
                );
            }
            "resume" => {
                let _ = set_paused(&config.presence_file, false);
                logger.info("Presence resumed.", None);
            }
            _ => {
                let msg = if is_paused(&config.presence_file) {
                    "Presence is PAUSED"
                } else {
                    "Presence is ACTIVE"
                };
                logger.info(msg, None);
            }
        }
        std::process::exit(0);
    }

    let errors = validate_config(&config);
    if !errors.is_empty() {
        for err in errors {
            logger.error(&err, None);
        }
        std::process::exit(1);
    }

    let mut start_meta = Map::new();
    start_meta.insert(
        "hermesHome".to_string(),
        Value::String(config.hermes_home.clone()),
    );
    start_meta.insert(
        "pollIntervalMs".to_string(),
        Value::from(config.poll_interval_ms),
    );
    start_meta.insert("dryRun".to_string(), Value::Bool(config.dry_run));
    start_meta.insert(
        "stealthMode".to_string(),
        Value::Bool(config.privacy.stealth_mode),
    );
    logger.info("Starting hermes-presence-personal", Some(&start_meta));

    let mut activity_manager = ActivityManager::new(config.clone(), Some(logger.clone()));
    let mut rpc_manager = DiscordRpcManager::new(config.clone(), logger.clone());

    let mut lock = if config.dry_run {
        InstanceLock {
            acquired: true,
            lock_path: None,
        }
    } else {
        enforce_single_instance(&config.presence_file)
    };

    if !lock.acquired {
        logger.warn(
            "Another hermes-presence companion is already running; exiting.",
            None,
        );
        std::process::exit(0);
    }

    rpc_manager.start();

    let mut paused_state = false;
    let mut tick = |activity_manager: &mut ActivityManager, rpc_manager: &mut DiscordRpcManager| {
        rpc_manager.maybe_reconnect();
        let paused = is_paused(&config.presence_file);
        if paused != paused_state {
            paused_state = paused;
            if paused {
                logger.info("Presence paused — clearing Discord activity", None);
                rpc_manager.clear_presence();
            } else {
                logger.info("Presence resumed", None);
            }
        }
        if paused {
            return;
        }
        let now = now_ms();
        let snapshot = activity_manager.collect(now);
        let payload = map_snapshot_to_presence(&snapshot, &config);
        rpc_manager.update_presence(&payload, now);
    };

    tick(&mut activity_manager, &mut rpc_manager);

    if config.dry_run && argv.iter().any(|a| a == "--once") {
        rpc_manager.stop();
        lock.release();
        return;
    }

    let running = Arc::new(AtomicBool::new(true));
    let r = Arc::clone(&running);
    let _ = ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    });

    let poll_step = Duration::from_millis(200);
    let poll_total = Duration::from_millis(config.poll_interval_ms);
    while running.load(Ordering::SeqCst) {
        let mut waited = Duration::ZERO;
        while waited < poll_total && running.load(Ordering::SeqCst) {
            let chunk = poll_step.min(poll_total - waited);
            thread::sleep(chunk);
            waited += chunk;
        }
        if !running.load(Ordering::SeqCst) {
            break;
        }
        tick(&mut activity_manager, &mut rpc_manager);
    }

    logger.info("Received shutdown signal, shutting down", None);
    rpc_manager.stop();
    lock.release();
}
