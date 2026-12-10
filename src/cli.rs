//! Command-line parsing.
//!
//! For now `tmploc` only opens the launcher window. The daemon commands
//! (`toggle`, `hide`, `reload`, `status`) come later.

use std::fmt;

pub const USAGE: &str = "\
Usage: tmploc [show] [--no-layer-shell]
       tmploc --help | --version

Options:
  --no-layer-shell  Open a normal window instead of a layer-shell overlay.
  -h, --help        Show this help.
  -V, --version     Show the version.";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShowOptions {
    /// Use a normal toplevel window, even if layer shell is available.
    pub no_layer_shell: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Show(ShowOptions),
    Help,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    UnknownArgument(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownArgument(arg) => write!(f, "unknown argument '{arg}'"),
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
    let mut options = ShowOptions::default();
    let mut saw_command = false;

    for arg in args {
        let arg = arg.into();
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--no-layer-shell" => options.no_layer_shell = true,
            "show" if !saw_command => saw_command = true,
            _ => return Err(ParseError::UnknownArgument(arg)),
        }
    }

    Ok(Command::Show(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Command, ParseError> {
        parse(args.iter().copied())
    }

    #[test]
    fn no_arguments_shows_the_launcher() {
        assert_eq!(parse_strs(&[]), Ok(Command::Show(ShowOptions::default())));
    }

    #[test]
    fn show_command_is_accepted() {
        assert_eq!(
            parse_strs(&["show"]),
            Ok(Command::Show(ShowOptions::default()))
        );
    }

    #[test]
    fn no_layer_shell_flag_is_parsed() {
        assert_eq!(
            parse_strs(&["show", "--no-layer-shell"]),
            Ok(Command::Show(ShowOptions {
                no_layer_shell: true
            }))
        );
    }

    #[test]
    fn help_and_version_win_over_other_arguments() {
        assert_eq!(parse_strs(&["show", "--help"]), Ok(Command::Help));
        assert_eq!(parse_strs(&["-V"]), Ok(Command::Version));
    }

    #[test]
    fn unknown_arguments_are_rejected() {
        assert_eq!(
            parse_strs(&["frobnicate"]),
            Err(ParseError::UnknownArgument("frobnicate".into()))
        );
        assert_eq!(
            parse_strs(&["show", "show"]),
            Err(ParseError::UnknownArgument("show".into()))
        );
    }
}
