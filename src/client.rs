//! The `tmploc <command>` side: send a request to the daemon, and start
//! the daemon first if it does not run.

use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use crate::ipc::{self, Reply, Request};
use crate::paths;

const START_TIMEOUT: Duration = Duration::from_secs(5);

pub fn run(request: Request, no_layer_shell: bool) -> ExitCode {
    let socket = paths::socket_file();
    let reply = match ipc::send(&socket, &request) {
        Ok(reply) => reply,
        Err(e) if is_not_running(&e) => match request {
            Request::Hide | Request::Quit => return ExitCode::SUCCESS,
            Request::Status => {
                println!("tmploc is not running");
                return ExitCode::from(3);
            }
            Request::Reload => {
                eprintln!("tmploc is not running");
                return ExitCode::FAILURE;
            }
            Request::Toggle
            | Request::Show
            | Request::Emoji
            | Request::Clipboard
            | Request::Query(_) => {
                let started =
                    std::env::current_exe().and_then(|exe| start_daemon(&exe, no_layer_shell));
                if let Err(e) = started {
                    eprintln!("tmploc: cannot start the daemon: {e}");
                    return ExitCode::FAILURE;
                }
                let request = if request == Request::Toggle {
                    Request::Show
                } else {
                    request
                };
                match ipc::send(&socket, &request) {
                    Ok(reply) => reply,
                    Err(e) => {
                        eprintln!("tmploc: the daemon does not answer: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
        },
        Err(e) => {
            eprintln!("tmploc: cannot reach the daemon: {e}");
            return ExitCode::FAILURE;
        }
    };

    match reply {
        Reply::Ok(body) => {
            if !body.is_empty() {
                println!("{body}");
            }
            ExitCode::SUCCESS
        }
        Reply::Error(message) => {
            eprintln!("tmploc: {message}");
            ExitCode::FAILURE
        }
    }
}

fn is_not_running(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused)
}

/// Starts `tmploc daemon` in its own process group, with its log in
/// `~/.local/state/tmploc/tmploc.log`, then waits for the socket.
fn start_daemon(exe: &std::path::Path, no_layer_shell: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(paths::state_dir())?;
    let log = std::fs::File::create(paths::log_file())?;

    let mut command = Command::new(exe);
    command.arg("daemon");
    if no_layer_shell {
        command.arg("--no-layer-shell");
    }
    command
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0);
    let mut child = command.spawn()?;

    let socket = paths::socket_file();
    let started = Instant::now();
    while started.elapsed() < START_TIMEOUT {
        if let Some(status) = child.try_wait()? {
            return Err(std::io::Error::other(format!(
                "it stopped with {status}; see {}",
                paths::display(&paths::log_file())
            )));
        }
        if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(std::io::Error::other(format!(
        "no answer after {} seconds; see {}",
        START_TIMEOUT.as_secs(),
        paths::display(&paths::log_file())
    )))
}

// ---- updates ----------------------------------------------------------------

fn ask(question: &str) -> bool {
    use std::io::Write;
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).is_ok()
        && matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

/// Stops the daemon and waits until its socket is gone.
fn stop_daemon() -> bool {
    let socket = paths::socket_file();
    if ipc::send(&socket, &Request::Quit).is_err() {
        return false;
    }
    let started = Instant::now();
    while started.elapsed() < START_TIMEOUT
        && std::os::unix::net::UnixStream::connect(&socket).is_ok()
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// `tmploc update`: looks for a release and, after a question, installs
/// it.
pub fn update(check_only: bool) -> ExitCode {
    use crate::update::{self, Check, Method};

    if update::managed_by_nomarchy() {
        println!("Nomarchy builds this tmploc. To update it, run: nomarchy update");
        return ExitCode::SUCCESS;
    }
    let config = crate::config::load().config;
    let Some(source) = update::Source::from_config(&config.updates) else {
        eprintln!(
            "tmploc: no release source is set. Set url and public_key in the [updates] \
             section of {}.",
            paths::display(&paths::config_file())
        );
        return ExitCode::FAILURE;
    };
    println!("Looking for a new release...");
    let check = match update::check(&source) {
        Ok(check) => check,
        Err(e) => {
            eprintln!("tmploc: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut saved = update::Saved::load();
    saved.record(&check, crate::storage::now());
    saved.save();
    let current = update::Version::current();
    let Check::Available(release) = check else {
        println!("tmploc {current} is the newest version.");
        return ExitCode::SUCCESS;
    };
    println!(
        "tmploc {} is available. You have {current}.",
        release.version
    );
    if !release.notes.is_empty() {
        println!("Release notes: {}", release.notes);
    }
    if check_only {
        return ExitCode::SUCCESS;
    }

    match update::method() {
        Err(e) => {
            eprintln!("tmploc: {e}");
            ExitCode::FAILURE
        }
        Ok(Method::ReadOnly { exe }) => {
            eprintln!(
                "tmploc: cannot replace {}. Install the new version in the same way as \
                 this one.",
                paths::display(&exe)
            );
            ExitCode::FAILURE
        }
        Ok(Method::Package { package }) => {
            let command = update::package_command(&package);
            println!("The package {package} owns tmploc. The update command is:");
            println!("  {}", command.join(" "));
            if !ask("Run it now?") {
                return ExitCode::SUCCESS;
            }
            match Command::new(&command[0]).args(&command[1..]).status() {
                Ok(status) if status.success() => {
                    if stop_daemon() {
                        println!("The daemon stopped. It starts again with the next shortcut.");
                    }
                    ExitCode::SUCCESS
                }
                Ok(status) => {
                    eprintln!("tmploc: the update command stopped with {status}");
                    ExitCode::FAILURE
                }
                Err(e) => {
                    eprintln!("tmploc: could not run {}: {e}", command[0]);
                    ExitCode::FAILURE
                }
            }
        }
        Ok(Method::Standalone { exe }) => {
            if !ask(&format!("Install tmploc {} now?", release.version)) {
                return ExitCode::SUCCESS;
            }
            println!("Downloading and checking...");
            if let Err(e) = update::install(&source, &release, &exe) {
                eprintln!("tmploc: {e}");
                eprintln!("tmploc {current} is still installed.");
                return ExitCode::FAILURE;
            }
            let was_running = stop_daemon();
            if was_running && let Err(e) = start_daemon(&exe, false) {
                eprintln!("tmploc: the new version does not start: {e}");
                if let Err(e) = update::rollback(&exe) {
                    eprintln!("tmploc: {e}");
                    return ExitCode::FAILURE;
                }
                let _ = start_daemon(&exe, false);
                eprintln!("tmploc {current} is installed again.");
                return ExitCode::FAILURE;
            }
            update::finish(&exe);
            saved.available = None;
            saved.save();
            println!("tmploc {} is installed.", release.version);
            ExitCode::SUCCESS
        }
    }
}

/// Runs in the old binary (`tmploc.previous`) after the launcher
/// installed an update: waits for the old daemon to stop, then starts the
/// new one. If the new one does not start, the old binary goes back.
pub fn finish_update(old_pid: u32) -> ExitCode {
    use crate::update;

    let notify = |title: &str, body: &str, error: bool| {
        crate::actions::notify(title, body, error);
    };
    let Ok(running) = update::current_exe() else {
        return ExitCode::FAILURE;
    };
    let exe = match running.to_string_lossy().strip_suffix(".previous") {
        Some(path) => std::path::PathBuf::from(path),
        None => running.clone(),
    };
    let proc = std::path::PathBuf::from(format!("/proc/{old_pid}"));
    let started = Instant::now();
    while proc.exists() && started.elapsed() < START_TIMEOUT {
        std::thread::sleep(Duration::from_millis(50));
    }
    if proc.exists() {
        // The old daemon still runs; keep the new binary in place, but
        // do not start a second daemon.
        notify(
            "tmploc update",
            "The old tmploc did not stop. Run 'tmploc quit', then open tmploc again.",
            true,
        );
        return ExitCode::FAILURE;
    }
    match start_daemon(&exe, false) {
        Ok(()) => {
            update::finish(&exe);
            let mut saved = update::Saved::load();
            saved.available = None;
            saved.save();
            let _ = ipc::send(&paths::socket_file(), &Request::Show);
            let version = Command::new(&exe)
                .arg("--version")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                .unwrap_or_default();
            notify("tmploc updated", &format!("{version} is installed."), false);
            ExitCode::SUCCESS
        }
        Err(e) => {
            let restored = update::rollback(&exe);
            let restarted = start_daemon(&exe, false);
            let detail = match (restored, restarted) {
                (Ok(()), Ok(())) => "The old version is installed again.".to_owned(),
                (Err(e), _) => e,
                (Ok(()), Err(e)) => format!("The old version is back, but it does not start: {e}"),
            };
            notify(
                "tmploc update failed",
                &format!("The new version does not start: {e}. {detail}"),
                true,
            );
            ExitCode::FAILURE
        }
    }
}
