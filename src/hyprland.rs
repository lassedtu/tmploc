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

#[derive(Debug, Clone, Deserialize)]
pub struct ClientWorkspace {
    #[serde(default)]
    pub id: Option<i64>,
}

/// A window, as `j/clients` gives it.
#[derive(Debug, Clone, Deserialize)]
pub struct Client {
    pub address: String,
    #[serde(default)]
    pub mapped: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub title: String,
    pub workspace: ClientWorkspace,
    #[serde(default)]
    pub floating: bool,
    /// 0 is the window that has focus now.
    #[serde(rename = "focusHistoryID", default)]
    pub focus_history_id: i64,
}

impl Client {
    /// Windows on a special workspace (for example a scratchpad) are
    /// left out: focusing them toggles the special workspace.
    pub fn is_normal(&self) -> bool {
        self.mapped
            && !self.hidden
            && valid_address(&self.address)
            && self.workspace.id.is_some_and(|id| id > 0)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Workspace {
    /// Special workspaces have no id (null).
    #[serde(default, deserialize_with = "id_or_zero")]
    pub id: i64,
    #[serde(default)]
    pub windows: i64,
    #[serde(default)]
    pub monitor: String,
}

fn id_or_zero<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(Option::<i64>::deserialize(d)?.unwrap_or(0))
}

/// A window operation. The values are checked when the operation is
/// made, so they are safe to put in a dispatch command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    FocusWindow(String),
    /// Moves a window to the workspace that has focus.
    BringWindow(String),
    MoveWindow(String, i64),
    ToggleFloating(String),
    ToggleFullscreen(String),
    CloseWindow(String),
    FocusWorkspace(i64),
}

fn valid_address(address: &str) -> bool {
    address
        .strip_prefix("0x")
        .is_some_and(|hex| !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

impl Op {
    fn address(&self) -> Option<&str> {
        match self {
            Self::FocusWindow(a)
            | Self::BringWindow(a)
            | Self::MoveWindow(a, _)
            | Self::ToggleFloating(a)
            | Self::ToggleFullscreen(a)
            | Self::CloseWindow(a) => Some(a),
            Self::FocusWorkspace(_) => None,
        }
    }

    /// The dispatch for Hyprland with a Lua configuration.
    fn lua(&self, active_workspace: i64) -> String {
        let w = |a: &str| format!("window = \"address:{a}\"");
        match self {
            Self::FocusWindow(a) => format!("hl.dsp.focus({{ {} }})", w(a)),
            Self::BringWindow(a) => format!(
                "hl.dsp.window.move({{ workspace = \"{active_workspace}\", follow = false, {} }})",
                w(a)
            ),
            Self::MoveWindow(a, id) => format!(
                "hl.dsp.window.move({{ workspace = \"{id}\", follow = false, {} }})",
                w(a)
            ),
            Self::ToggleFloating(a) => {
                format!("hl.dsp.window.float({{ action = \"toggle\", {} }})", w(a))
            }
            Self::ToggleFullscreen(a) => format!(
                "hl.dsp.window.fullscreen({{ mode = \"fullscreen\", action = \"toggle\", {} }})",
                w(a)
            ),
            Self::CloseWindow(a) => format!("hl.dsp.window.close({{ {} }})", w(a)),
            Self::FocusWorkspace(id) => format!("hl.dsp.focus({{ workspace = \"{id}\" }})"),
        }
    }

    /// The dispatch for Hyprland with a hyprlang configuration.
    fn legacy(&self, active_workspace: i64) -> String {
        match self {
            Self::FocusWindow(a) => format!("focuswindow address:{a}"),
            Self::BringWindow(a) => {
                format!("movetoworkspacesilent {active_workspace},address:{a}")
            }
            Self::MoveWindow(a, id) => format!("movetoworkspacesilent {id},address:{a}"),
            Self::ToggleFloating(a) => format!("togglefloating address:{a}"),
            Self::ToggleFullscreen(a) => {
                format!("focuswindow address:{a}\nfullscreen 0")
            }
            Self::CloseWindow(a) => format!("closewindow address:{a}"),
            Self::FocusWorkspace(id) => format!("workspace {id}"),
        }
    }
}

/// Runs a window operation. It tries the Lua form first, then the
/// older form.
pub fn run(op: &Op) -> Result<(), String> {
    if op.address().is_some_and(|a| !valid_address(a)) {
        return Err("The window address is not valid".into());
    }
    let active = active_workspace().unwrap_or(1);
    let lua = format!("dispatch {}", op.lua(active));
    let reply = request(&lua).map_err(|e| format!("Hyprland: {e}"))?;
    if reply.trim() == "ok" {
        return Ok(());
    }
    tracing::debug!(
        "lua dispatch failed ({}), trying the older form",
        reply.trim()
    );
    for line in op.legacy(active).lines() {
        let reply = request(&format!("dispatch {line}")).map_err(|e| format!("Hyprland: {e}"))?;
        if reply.trim() != "ok" {
            return Err(format!("Hyprland: {}", reply.trim()));
        }
    }
    Ok(())
}

pub fn clients() -> Option<Vec<Client>> {
    let reply = request("j/clients")
        .inspect_err(|e| tracing::debug!("hyprland clients: {e}"))
        .ok()?;
    serde_json::from_str(&reply).ok()
}

pub fn workspaces() -> Option<Vec<Workspace>> {
    let reply = request("j/workspaces").ok()?;
    serde_json::from_str(&reply).ok()
}

pub fn active_workspace() -> Option<i64> {
    let reply = request("j/activeworkspace").ok()?;
    serde_json::from_str::<Workspace>(&reply).ok().map(|w| w.id)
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
    fn parses_clients_and_skips_special_windows() {
        let json = r#"[
          {"address":"0xabc","mapped":true,"hidden":false,"class":"foot","title":"~",
           "workspace":{"id":2,"name":"2"},"floating":false,"pid":7,"focusHistoryID":0},
          {"address":"0xdef","mapped":true,"hidden":false,"class":"wez","title":"q",
           "workspace":{"address":"special:q","type":"special","name":"special:q"}}
        ]"#;
        let clients: Vec<Client> = serde_json::from_str(json).unwrap();
        assert!(clients[0].is_normal());
        assert!(!clients[1].is_normal());
    }

    #[test]
    fn dispatches_use_only_checked_values() {
        let op = Op::MoveWindow("0xabc".into(), 3);
        assert_eq!(
            op.lua(1),
            r#"hl.dsp.window.move({ workspace = "3", follow = false, window = "address:0xabc" })"#
        );
        assert_eq!(op.legacy(1), "movetoworkspacesilent 3,address:0xabc");
        assert!(valid_address("0xAbC1"));
        assert!(!valid_address("0x\" }) os.execute(\"x"));
        assert!(!valid_address("abc"));
    }

    #[test]
    fn special_workspaces_have_id_zero() {
        let json = r#"[{"id":1,"windows":1},{"id":null,"name":"special:q","windows":1}]"#;
        let ws: Vec<Workspace> = serde_json::from_str(json).unwrap();
        assert_eq!(ws[1].id, 0);
    }

    #[test]
    fn garbage_is_none() {
        assert!(parse_monitors("unknown request").is_none());
    }
}
