//! Hyprland IPC.
//!
//! The rest of tmploc only sees the small types here, not the raw IPC
//! messages.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Monitor {
    pub name: String,
    #[serde(default)]
    pub focused: bool,
}

fn socket_path() -> Option<PathBuf> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(
        crate::paths::runtime_dir()
            .join("hypr")
            .join(signature)
            .join(".socket.sock"),
    )
}

fn request(command: &str) -> std::io::Result<String> {
    let path = socket_path().ok_or_else(|| std::io::Error::other("not running under Hyprland"))?;
    let mut stream = UnixStream::connect(path)?;
    let timeout = Some(Duration::from_millis(300));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    stream.write_all(command.as_bytes())?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}

pub fn parse_monitors(json: &str) -> Option<Vec<Monitor>> {
    serde_json::from_str(json).ok()
}

/// The name (connector) of the monitor that has focus, for example `eDP-1`.
pub fn focused_monitor() -> Option<String> {
    let reply = request("j/monitors")
        .inspect_err(|e| tracing::debug!("hyprland monitors: {e}"))
        .ok()?;
    parse_monitors(&reply)?
        .into_iter()
        .find(|m| m.focused)
        .map(|m| m.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_focused_monitor() {
        let json = r#"[{"id":0,"name":"eDP-1","focused":false,"width":2560},
                       {"id":1,"name":"DP-2","focused":true,"extra":[1,2]}]"#;
        let monitors = parse_monitors(json).unwrap();
        assert_eq!(monitors.iter().find(|m| m.focused).unwrap().name, "DP-2");
    }

    #[test]
    fn garbage_is_none() {
        assert!(parse_monitors("unknown request").is_none());
    }
}
