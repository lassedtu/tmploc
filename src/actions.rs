//! Running actions that open things outside tmploc.

use std::path::Path;

use gtk4::gdk;
use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::prelude::*;

fn launch_context() -> Option<gio::AppLaunchContext> {
    gdk::Display::default().map(|d| d.app_launch_context().upcast())
}

pub fn launch_app(info: &gio_unix::DesktopAppInfo) -> Result<(), String> {
    info.launch(&[], launch_context().as_ref())
        .map_err(|e| format!("Could not open {}: {}", info.display_name(), e.message()))
}

pub fn launch_app_action(info: &gio_unix::DesktopAppInfo, action: &str) {
    info.launch_action(action, launch_context().as_ref());
}

pub fn open_uri(uri: &str) -> Result<(), String> {
    gio::AppInfo::launch_default_for_uri(uri, launch_context().as_ref())
        .map_err(|e| format!("Could not open {uri}: {}", e.message()))
}

pub fn open_path(path: &Path) -> Result<(), String> {
    if path.symlink_metadata().is_err() {
        return Err(format!(
            "{} does not exist any more",
            crate::paths::display(path)
        ));
    }
    open_uri(&gio::File::for_path(path).uri())
}

/// Opens the directory that holds `path`.
pub fn reveal_path(path: &Path) -> Result<(), String> {
    let parent = path.parent().unwrap_or(path);
    open_path(parent)
}

pub fn copy_text(text: &str) {
    if let Some(display) = gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}

/// Runs a user-defined command. No shell is used. The output is handled
/// on a worker thread; errors show as a notification.
pub fn run_script(run: &crate::providers::scripts::Run) -> Result<(), String> {
    use crate::config::ScriptOutput;
    use std::process::{Command, Stdio};

    let (program, args) = run
        .argv
        .split_first()
        .ok_or_else(|| format!("{} has no command", run.title))?;
    let mut command = if run.terminal {
        let mut c = Command::new("xdg-terminal-exec");
        c.arg(program).args(args);
        c
    } else {
        let mut c = Command::new(program);
        c.args(args);
        c
    };
    command.current_dir(&run.cwd).stdin(Stdio::null());
    let capture = !run.terminal;
    if capture {
        command.stdout(if run.output == ScriptOutput::None {
            Stdio::null()
        } else {
            Stdio::piped()
        });
        command.stderr(Stdio::piped());
    }
    let child = command
        .spawn()
        .map_err(|e| format!("Could not run {}: {e}", run.title))?;
    tracing::info!("running '{}' (pid {})", run.title, child.id());

    let run = run.clone();
    std::thread::spawn(move || {
        let output = match child.wait_with_output() {
            Ok(o) => o,
            Err(e) => {
                notify(
                    &run.title,
                    &format!("Could not wait for the command: {e}"),
                    true,
                );
                return;
            }
        };
        let stdout = String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned();
        let stderr = String::from_utf8_lossy(&output.stderr)
            .trim_end()
            .to_owned();
        if !output.status.success() {
            let detail = if stderr.is_empty() {
                output.status.to_string()
            } else {
                stderr
            };
            tracing::warn!("'{}' failed: {detail}", run.title);
            notify(&format!("{} failed", run.title), &detail, true);
            return;
        }
        match run.output {
            ScriptOutput::None => {}
            ScriptOutput::Notify => {
                let body = if stdout.is_empty() { "Done" } else { &stdout };
                notify(&run.title, body, false);
            }
            ScriptOutput::Copy => {
                let copied = Command::new("wl-copy")
                    .arg("--")
                    .arg(&stdout)
                    .status()
                    .is_ok_and(|s| s.success());
                if copied {
                    notify(&run.title, "The output is on the clipboard", false);
                } else {
                    notify(&run.title, "Could not copy the output (wl-copy)", true);
                }
            }
        }
    });
    Ok(())
}

/// Shows a desktop notification. The text is shortened.
pub fn notify(title: &str, body: &str, error: bool) {
    let body: String = body.chars().take(500).collect();
    let mut command = std::process::Command::new("notify-send");
    command.args(["--app-name", "tmploc"]);
    if error {
        command.args(["--urgency", "critical"]);
    }
    command.arg("--").arg(title).arg(body);
    if let Err(e) = command.status() {
        tracing::warn!("notify-send failed: {e}");
    }
}
