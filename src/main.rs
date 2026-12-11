//! tmploc: a keyboard-first launcher for Omarchy and Nomarchy.

mod actions;
mod cli;
mod client;
mod clipboard;
mod config;
mod daemon;
mod hyprland;
mod ipc;
mod logging;
mod net;
mod paths;
mod pomodoro;
mod providers;
mod search;
mod storage;
mod theme;
mod ui;
mod update;

use std::process::ExitCode;

fn main() -> ExitCode {
    let command = match cli::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("tmploc: {error}\n");
            eprintln!("{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };

    match command {
        cli::Command::Help => {
            println!("{}", cli::USAGE);
            ExitCode::SUCCESS
        }
        cli::Command::Version => {
            println!("tmploc {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        cli::Command::Client {
            request,
            no_layer_shell,
        } => client::run(request, no_layer_shell),
        cli::Command::ClipboardStore => clipboard::store_from_stdin(),
        cli::Command::Update { check_only } => client::update(check_only),
        cli::Command::FinishUpdate(pid) => {
            logging::init();
            client::finish_update(pid)
        }
        cli::Command::Daemon { no_layer_shell } => {
            logging::init();
            daemon::run(no_layer_shell)
        }
    }
}
