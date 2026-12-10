//! tmploc: a keyboard-first launcher for Omarchy Linux.

mod cli;
mod logging;
mod ui;

use std::process::ExitCode;

fn main() -> ExitCode {
    let command = match cli::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("tmploc: {error}");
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
        cli::Command::Show(options) => {
            logging::init();
            ui::run(&options)
        }
    }
}
