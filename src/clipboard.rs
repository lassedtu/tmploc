//! Clipboard history.
//!
//! The daemon runs `wl-paste --type text --watch tmploc clipboard-store`.
//! For each new clipboard text, wl-paste starts `tmploc clipboard-store`
//! with the text on standard input. That process checks the text and
//! saves it in the database. The daemon reads the database when the
//! clipboard view opens.
//!
//! Text is not saved if a password manager marks it as secret, if it
//! matches an ignore pattern, or if it is too long. Old entries are
//! deleted after the retention period.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitCode, Stdio};

use crate::config::{self, ClipboardConfig};
use crate::paths;
use crate::storage::{self, Storage};

/// MIME types that password managers use to mark a secret.
const SECRET_TYPES: &[&str] = &["x-kde-passwordManagerHint"];

fn pid_file() -> PathBuf {
    paths::runtime_dir().join("tmploc-clipboard.pid")
}

/// Decides if a text can go in the history.
pub fn should_store(text: &str, config: &ClipboardConfig) -> bool {
    if text.trim().is_empty() || text.chars().count() > config.max_chars {
        return false;
    }
    let lower = text.to_lowercase();
    !config
        .ignore
        .iter()
        .filter(|p| !p.is_empty())
        .any(|p| lower.contains(&p.to_lowercase()))
}

fn offered_types() -> Vec<String> {
    Command::new("wl-paste")
        .arg("--list-types")
        .stderr(Stdio::null())
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// `tmploc clipboard-store`: saves standard input in the history.
pub fn store_from_stdin() -> ExitCode {
    let config = config::load().config.clipboard;
    let mut buf = Vec::new();
    // Read at most a little more than the limit; a longer text is skipped.
    let limit = (config.max_chars as u64)
        .saturating_mul(4)
        .saturating_add(4);
    if std::io::stdin().take(limit).read_to_end(&mut buf).is_err() {
        return ExitCode::FAILURE;
    }
    if !config.enabled {
        return ExitCode::SUCCESS;
    }
    let Ok(text) = String::from_utf8(buf) else {
        return ExitCode::SUCCESS;
    };
    // wl-paste adds no newline, but some programs copy one at the end.
    let text = text.strip_suffix('\n').unwrap_or(&text);
    if !should_store(text, &config) {
        return ExitCode::SUCCESS;
    }
    let types = offered_types();
    if types.iter().any(|t| SECRET_TYPES.contains(&t.as_str())) {
        return ExitCode::SUCCESS;
    }
    match Storage::open(&paths::database_file()).and_then(|s| {
        s.store_clip(text, storage::now())?;
        s.prune_clips(config.max_items, config.retention_days, storage::now())
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tmploc: cannot save the clipboard entry: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The wl-paste process that feeds the history.
pub struct Watcher {
    child: Child,
}

impl Watcher {
    pub fn start() -> std::io::Result<Self> {
        stop_stale();
        let exe = std::env::current_exe()?;
        let child = Command::new("wl-paste")
            .args(["--type", "text", "--watch"])
            .arg(exe)
            .arg("clipboard-store")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()?;
        let _ = std::fs::write(pid_file(), child.id().to_string());
        tracing::info!("clipboard history on (wl-paste pid {})", child.id());
        Ok(Self { child })
    }

    pub fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(pid_file());
        tracing::info!("clipboard history off");
    }
}

/// Stops a watcher that a daemon started before it stopped without
/// cleanup. Only a process that is a tmploc clipboard watcher is stopped.
pub fn stop_stale() {
    let Ok(pid) = std::fs::read_to_string(pid_file()) else {
        return;
    };
    let pid = pid.trim();
    if pid.is_empty() || !pid.chars().all(|c| c.is_ascii_digit()) {
        return;
    }
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let cmdline = String::from_utf8_lossy(&cmdline);
    if cmdline.contains("wl-paste") && cmdline.contains("clipboard-store") {
        let _ = Command::new("kill").arg(pid).status();
        tracing::info!("stopped an old clipboard watcher (pid {pid})");
    }
    let _ = std::fs::remove_file(pid_file());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters() {
        let config = ClipboardConfig {
            ignore: vec!["BEGIN PRIVATE KEY".into(), String::new()],
            max_chars: 10,
            ..ClipboardConfig::default()
        };
        assert!(should_store("hello", &config));
        assert!(!should_store("   \n", &config));
        assert!(!should_store("0123456789x", &config));
        assert!(!should_store("begin private key", &config));
    }
}
