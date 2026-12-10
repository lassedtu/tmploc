//! The daemon: one process that owns the launcher window.
//!
//! A lock file makes sure that only one daemon runs. The daemon listens on
//! a Unix socket in `$XDG_RUNTIME_DIR` with mode 0600.

use std::fs::{File, TryLockError};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use gtk4::prelude::*;
use gtk4::{gio, glib};

use crate::ipc::{self, Reply, Request};
use crate::paths;
use crate::ui::{self, Launcher};

pub fn run(no_layer_shell: bool) -> ExitCode {
    let lock_path = paths::lock_file();
    let lock = match File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!("tmploc: cannot open {}: {e}", lock_path.display());
            return ExitCode::FAILURE;
        }
    };
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            eprintln!("tmploc: the daemon is already running");
            return ExitCode::FAILURE;
        }
        Err(TryLockError::Error(e)) => {
            eprintln!("tmploc: cannot lock {}: {e}", lock_path.display());
            return ExitCode::FAILURE;
        }
    }

    // This process holds the lock, so a socket file that exists is from a daemon that
    // stopped without cleanup.
    let socket = paths::socket_file();
    let _ = std::fs::remove_file(&socket);
    let listener = match UnixListener::bind(&socket) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("tmploc: cannot listen on {}: {e}", socket.display());
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600)) {
        tracing::warn!("cannot set the socket permissions: {e}");
    }
    tracing::info!(
        "daemon started (pid {}), socket {}",
        std::process::id(),
        socket.display()
    );

    let app = gtk4::Application::builder()
        .application_id(ui::APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let listener = Arc::new(listener);
    app.connect_activate(move |app| {
        let launcher = Launcher::new(app, no_layer_shell);
        serve(Arc::clone(&listener), launcher);
    });

    let status = app.run_with_args::<&str>(&[]);
    let _ = std::fs::remove_file(&socket);
    drop(lock);
    tracing::info!("daemon stopped");
    if status == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Accepts clients on a worker thread and handles each request on the GTK
/// thread.
fn serve(listener: Arc<UnixListener>, launcher: Rc<Launcher>) {
    glib::spawn_future_local(async move {
        loop {
            let l = Arc::clone(&listener);
            let accepted = gio::spawn_blocking(move || {
                let (stream, _) = l.accept()?;
                let request = ipc::read_request(&stream);
                Ok::<(UnixStream, Result<Request, String>), std::io::Error>((stream, request))
            })
            .await;
            match accepted {
                Ok(Ok((mut stream, request))) => {
                    let reply = match request {
                        Ok(request) => {
                            tracing::debug!("request: {}", request.as_str());
                            launcher.handle(request)
                        }
                        Err(e) if e == ipc::EMPTY_REQUEST => continue,
                        Err(e) => {
                            tracing::warn!("bad request: {e}");
                            Reply::Error(e)
                        }
                    };
                    let _ = stream.write_all(reply.encode().as_bytes());
                }
                Ok(Err(e)) => {
                    tracing::warn!("accept failed: {e}");
                    glib::timeout_future(std::time::Duration::from_millis(100)).await;
                }
                Err(_) => {
                    tracing::error!("the socket worker failed");
                    glib::timeout_future(std::time::Duration::from_millis(100)).await;
                }
            }
        }
    });
}
