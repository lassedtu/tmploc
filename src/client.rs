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
    let reply = match ipc::send(&socket, request) {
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
            Request::Toggle | Request::Show | Request::Emoji | Request::Clipboard => {
                if let Err(e) = start_daemon(no_layer_shell) {
                    eprintln!("tmploc: cannot start the daemon: {e}");
                    return ExitCode::FAILURE;
                }
                let request = if request == Request::Toggle {
                    Request::Show
                } else {
                    request
                };
                match ipc::send(&socket, request) {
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
fn start_daemon(no_layer_shell: bool) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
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
