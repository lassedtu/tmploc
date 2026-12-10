//! Logging setup.
//!
//! Set `TMPLOC_LOG` to change the filter, for example `TMPLOC_LOG=debug`.
//! The default is `info`.

use std::io::IsTerminal;

use tracing_subscriber::EnvFilter;

pub const ENV_VAR: &str = "TMPLOC_LOG";

pub fn init() {
    let filter = EnvFilter::try_from_env(ENV_VAR).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();
}
