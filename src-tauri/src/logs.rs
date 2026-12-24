//! In-memory log for bug reports. Secrets are masked before a line is stored,
//! so an exported log is safe to send to someone else.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

const MAX_LINES: usize = 2000;
const MIN_SECRET_LENGTH: usize = 6;
const MASK: &str = "[hidden]";

#[derive(Default)]
struct LogState {
    lines: VecDeque<String>,
    secrets: Vec<String>,
}

fn state() -> &'static Mutex<LogState> {
    static STATE: OnceLock<Mutex<LogState>> = OnceLock::new();
    STATE.get_or_init(Mutex::default)
}

/// Registers a value (cookie, stream key, API key) that must never appear in the log.
pub fn register_secret(value: &str) {
    if value.len() < MIN_SECRET_LENGTH {
        return;
    }
    let mut state = state().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if !state.secrets.iter().any(|secret| secret == value) {
        state.secrets.push(value.to_owned());
    }
}

fn redact(message: &str, secrets: &[String]) -> String {
    secrets
        .iter()
        .fold(message.to_owned(), |text, secret| text.replace(secret.as_str(), MASK))
}

fn write(level: &str, scope: &str, message: &str) {
    let mut state = state().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let line = format!(
        "{} {level} [{scope}] {}",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
        redact(message, &state.secrets)
    );
    if state.lines.len() == MAX_LINES {
        state.lines.pop_front();
    }
    state.lines.push_back(line);
}

pub fn info(scope: &str, message: &str) {
    write("INFO", scope, message);
}

pub fn warn(scope: &str, message: &str) {
    write("WARN", scope, message);
}

pub fn error(scope: &str, message: &str) {
    write("ERROR", scope, message);
}

pub fn dump() -> String {
    let state = state().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let header = format!(
        "StreamerPal {} on {} {}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    state.lines.iter().fold(header, |mut text, line| {
        text.push_str(line);
        text.push('\n');
        text
    })
}

/// Lets the front end add its own lines (for example read-aloud failures).
#[tauri::command]
pub fn log_write(level: String, scope: String, message: String) {
    match level.as_str() {
        "error" => error(&scope, &message),
        "warn" => warn(&scope, &message),
        _ => info(&scope, &message),
    }
}

#[tauri::command]
pub fn logs_export(path: String) -> Result<(), String> {
    std::fs::write(path, dump()).map_err(|_| "io".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_registered_secrets() {
        let secrets = vec!["sk-very-secret".to_owned()];
        assert_eq!(redact("key=sk-very-secret done", &secrets), "key=[hidden] done");
    }

    #[test]
    fn dump_never_contains_a_registered_secret() {
        register_secret("stream-key-123456");
        info("test", "pushing with stream-key-123456");
        let dumped = dump();
        assert!(!dumped.contains("stream-key-123456"));
        assert!(dumped.contains("[hidden]"));
    }

    #[test]
    fn ignores_values_too_short_to_be_secrets() {
        register_secret("abc");
        info("test", "abc is fine");
        assert!(dump().contains("abc is fine"));
    }
}
