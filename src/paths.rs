//! Standard file locations (XDG base directories).

use std::env;
use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("tmploc")
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("tmploc")
}

pub fn database_file() -> PathBuf {
    data_dir().join("tmploc.db")
}

pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("tmploc")
}

pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("tmploc")
}

pub fn log_file() -> PathBuf {
    state_dir().join("tmploc.log")
}

pub fn omarchy_state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("omarchy")
}

pub fn omarchy_config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("omarchy")
}

pub fn nomarchy_current_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("nomarchy/current")
}

/// The directory for the socket and the lock file.
pub fn runtime_dir() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(env::temp_dir)
}

pub fn socket_file() -> PathBuf {
    runtime_dir().join("tmploc.sock")
}

pub fn lock_file() -> PathBuf {
    runtime_dir().join("tmploc.lock")
}

/// Expands a leading `~` or `~/`.
/// Finds an executable program in `PATH`.
pub fn find_program(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        home()
    } else if let Some(rest) = path.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(path)
    }
}

/// Shows a path with `~` in place of the home directory.
pub fn display(path: &Path) -> String {
    let home = home();
    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_expansion_and_display_round_trip() {
        let expanded = expand_tilde("~/Documents");
        assert!(expanded.is_absolute() || home() == Path::new("/"));
        assert_eq!(display(&expanded), "~/Documents");
        assert_eq!(expand_tilde("/etc"), PathBuf::from("/etc"));
        assert_eq!(display(&home()), "~");
    }
}
