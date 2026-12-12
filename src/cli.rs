//! Command-line parsing.

use std::fmt;

use crate::ipc::Request;

pub const USAGE: &str = "\
Usage: tmploc [COMMAND] [--no-layer-shell]

Commands:
  toggle    Open the launcher, or close it if it is open (default)
  show      Open the launcher
  hide      Close the launcher
  reload    Read the settings, the theme and the applications again
  status    Show the status of the daemon
  quit      Stop the daemon
  emoji     Open the launcher in the emoji view
  clipboard Open the launcher in the clipboard view
  query T   Open the launcher with the text T in the search field
  update    Look for a new release and install it (--check: only look)
  daemon    Run the daemon in the foreground

Options:
  --no-layer-shell  Use a normal window instead of a layer-shell overlay.
  -h, --help        Show this help.
  -V, --version     Show the version.

The commands start the daemon if it does not run.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Client {
        request: Request,
        no_layer_shell: bool,
    },
    Daemon {
        no_layer_shell: bool,
    },
    /// Internal: wl-paste runs this for each new clipboard text.
    ClipboardStore,
    Update {
        check_only: bool,
    },
    /// Internal: the new binary runs this after an update from the
    /// launcher. The value is the PID of the old daemon.
    FinishUpdate(u32),
    Help,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    UnknownArgument(String),
    TooManyCommands(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownArgument(arg) => write!(f, "unknown argument '{arg}'"),
            Self::TooManyCommands(arg) => write!(f, "only one command is allowed ('{arg}')"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parses the arguments after the program name.
pub fn parse<I, S>(args: I) -> Result<Command, ParseError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut no_layer_shell = false;
    let mut command: Option<&str> = None;
    let args: Vec<String> = args.into_iter().map(Into::into).collect();

    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["query", text] => {
            return Ok(Command::Client {
                request: Request::Query((*text).to_owned()),
                no_layer_shell: false,
            });
        }
        ["update"] => return Ok(Command::Update { check_only: false }),
        ["update", "--check"] | ["--check", "update"] => {
            return Ok(Command::Update { check_only: true });
        }
        ["finish-update", pid] => {
            return pid
                .parse()
                .map(Command::FinishUpdate)
                .map_err(|_| ParseError::UnknownArgument((*pid).to_owned()));
        }
        _ => {}
    }

    for arg in args {
        match arg.as_str() {
            "-h" | "--help" | "help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--no-layer-shell" => no_layer_shell = true,
            "clipboard-store" if command.is_none() => return Ok(Command::ClipboardStore),
            name @ ("daemon" | "toggle" | "show" | "hide" | "reload" | "status" | "quit"
            | "emoji" | "clipboard") => {
                if command.is_some() {
                    return Err(ParseError::TooManyCommands(arg));
                }
                command = Some(match name {
                    "daemon" => "daemon",
                    other => Request::parse(other).map_or("toggle", |r| r.as_str()),
                });
            }
            _ => return Err(ParseError::UnknownArgument(arg)),
        }
    }

    Ok(match command {
        Some("daemon") => Command::Daemon { no_layer_shell },
        Some(name) => Command::Client {
            request: Request::parse(name).unwrap_or(Request::Toggle),
            no_layer_shell,
        },
        None => Command::Client {
            request: Request::Toggle,
            no_layer_shell,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Command, ParseError> {
        parse(args.iter().copied())
    }

    fn client(request: Request) -> Command {
        Command::Client {
            request,
            no_layer_shell: false,
        }
    }

    #[test]
    fn no_arguments_toggles() {
        assert_eq!(parse_strs(&[]), Ok(client(Request::Toggle)));
    }

    #[test]
    fn every_request_is_a_command() {
        for request in Request::ALL {
            assert_eq!(parse_strs(&[request.as_str()]), Ok(client(request)));
        }
        assert_eq!(
            parse_strs(&["query", "nm theme "]),
            Ok(client(Request::Query("nm theme ".into())))
        );
    }

    #[test]
    fn daemon_and_flag() {
        assert_eq!(
            parse_strs(&["daemon", "--no-layer-shell"]),
            Ok(Command::Daemon {
                no_layer_shell: true
            })
        );
        assert_eq!(
            parse_strs(&["--no-layer-shell", "show"]),
            Ok(Command::Client {
                request: Request::Show,
                no_layer_shell: true
            })
        );
    }

    #[test]
    fn help_and_version_win() {
        assert_eq!(parse_strs(&["show", "--help"]), Ok(Command::Help));
        assert_eq!(parse_strs(&["-V"]), Ok(Command::Version));
    }

    #[test]
    fn bad_arguments_are_rejected() {
        assert_eq!(
            parse_strs(&["frobnicate"]),
            Err(ParseError::UnknownArgument("frobnicate".into()))
        );
        assert_eq!(
            parse_strs(&["show", "hide"]),
            Err(ParseError::TooManyCommands("hide".into()))
        );
    }
}
