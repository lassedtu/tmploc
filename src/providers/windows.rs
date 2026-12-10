//! Open windows and workspaces, from Hyprland.
//!
//! The list is read each time the launcher opens, so it is never old.

use crate::hyprland::{self, Client, Op, Workspace};
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// The application that owns a window.
struct AppInfo {
    id: String,
    name: String,
    icon: Icon,
}

/// The open windows and workspaces.
#[derive(Default)]
pub struct Loaded {
    pub items: Vec<Item>,
    /// Application id and window address. The window that had focus
    /// last comes first.
    pub open_apps: Vec<(String, String)>,
}

/// Finds the application of a window class in the application list.
fn find_app(class: &str, apps: &[Item]) -> Option<AppInfo> {
    if class.is_empty() {
        return None;
    }
    let class = class.to_lowercase();
    apps.iter()
        .find(|app| {
            let wm_class = match app.actions.first().map(|a| &a.kind) {
                Some(ActionKind::LaunchApp(info)) => {
                    info.startup_wm_class().map(|c| c.to_lowercase())
                }
                _ => None,
            };
            let desktop_id = app
                .id
                .strip_prefix("app:")
                .unwrap_or(&app.id)
                .trim_end_matches(".desktop")
                .to_lowercase();
            wm_class.as_deref() == Some(class.as_str())
                || desktop_id == class
                || desktop_id.rsplit('.').next() == Some(class.as_str())
        })
        .map(|app| AppInfo {
            id: app.id.clone(),
            name: app.title.clone(),
            icon: app.icon.clone(),
        })
}

fn window_item(client: &Client, workspaces: &[i64], app: Option<AppInfo>) -> Item {
    let app_name = app
        .as_ref()
        .map_or_else(|| client.class.clone(), |a| a.name.clone());
    let workspace = client.workspace.id.unwrap_or_default();
    let address = client.address.clone();

    let mut actions = vec![
        Action::new(
            "Focus Window",
            ActionKind::Window(Op::FocusWindow(address.clone())),
        ),
        Action::new(
            "Move to This Workspace",
            ActionKind::Window(Op::BringWindow(address.clone())),
        ),
    ];
    // The workspaces in use, and the next empty one.
    let next_empty = workspaces.iter().max().map_or(1, |m| m + 1);
    for &id in workspaces.iter().chain(std::iter::once(&next_empty)) {
        if id != workspace {
            actions.push(Action::new(
                format!("Move to Workspace {id}"),
                ActionKind::Window(Op::MoveWindow(address.clone(), id)),
            ));
        }
    }
    actions.extend([
        Action::new(
            if client.floating {
                "Tile Window"
            } else {
                "Float Window"
            },
            ActionKind::Window(Op::ToggleFloating(address.clone())),
        ),
        Action::new(
            "Toggle Fullscreen",
            ActionKind::Window(Op::ToggleFullscreen(address.clone())),
        ),
        Action::new(
            "Close Window",
            ActionKind::Window(Op::CloseWindow(address.clone())),
        ),
    ]);

    let title = if client.title.trim().is_empty() {
        app_name.clone()
    } else {
        client.title.clone()
    };
    let mut keywords = vec![client.class.clone(), "window".to_owned()];
    if let Some(app) = &app {
        keywords.push(app.name.clone());
    }
    Item {
        id: format!("window:{address}"),
        title,
        subtitle: format!("{app_name} · Workspace {workspace}"),
        icon: app.map_or(Icon::Named("window-new"), |a| a.icon),
        category: Category::Window,
        keywords,
        actions,
        // Window addresses change, so they do not go in the history.
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "",
    }
}

fn workspace_item(workspace: &Workspace) -> Item {
    let windows = match workspace.windows {
        1 => "1 window".to_owned(),
        n => format!("{n} windows"),
    };
    Item {
        id: format!("workspace:{}", workspace.id),
        title: format!("Workspace {}", workspace.id),
        subtitle: format!("{windows} · {}", workspace.monitor),
        icon: Icon::Named("preferences-desktop-display"),
        category: Category::Workspace,
        keywords: vec!["workspace".into(), "desktop".into()],
        actions: vec![Action::new(
            "Go to Workspace",
            ActionKind::Window(Op::FocusWorkspace(workspace.id)),
        )],
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "",
    }
}

/// Builds the window and workspace items from Hyprland data.
pub fn items_from(clients: &[Client], workspaces: &[Workspace], apps: &[Item]) -> Loaded {
    let mut ids: Vec<i64> = workspaces
        .iter()
        .map(|w| w.id)
        .filter(|&id| id > 0)
        .collect();
    ids.sort_unstable();
    let mut clients: Vec<&Client> = clients.iter().filter(|c| c.is_normal()).collect();
    // The window that had focus last comes first.
    clients.sort_by_key(|c| c.focus_history_id);
    let mut open_apps = Vec::new();
    let mut items: Vec<Item> = clients
        .into_iter()
        .map(|c| {
            let app = find_app(&c.class, apps);
            if let Some(app) = &app {
                open_apps.push((app.id.clone(), c.address.clone()));
            }
            window_item(c, &ids, app)
        })
        .collect();
    let mut normal: Vec<&Workspace> = workspaces.iter().filter(|w| w.id > 0).collect();
    normal.sort_by_key(|w| w.id);
    items.extend(normal.into_iter().map(workspace_item));
    Loaded { items, open_apps }
}

/// Reads the windows and workspaces. Outside Hyprland, the list is empty.
pub fn load(apps: &[Item]) -> Loaded {
    let Some(clients) = hyprland::clients() else {
        return Loaded::default();
    };
    let workspaces = hyprland::workspaces().unwrap_or_default();
    items_from(&clients, &workspaces, apps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_windows_and_workspaces() {
        let clients: Vec<Client> = serde_json::from_str(
            r#"[
              {"address":"0x2","mapped":true,"class":"foot","title":"",
               "workspace":{"id":2,"name":"2"},"focusHistoryID":1},
              {"address":"0x1","mapped":true,"class":"firefox","title":"News",
               "workspace":{"id":1,"name":"1"},"floating":true,"focusHistoryID":0},
              {"address":"0x3","mapped":true,"class":"x","title":"Scratch",
               "workspace":{"id":-98,"name":"special:s"}}
            ]"#,
        )
        .unwrap();
        let workspaces: Vec<Workspace> = serde_json::from_str(
            r#"[{"id":1,"name":"1","windows":1,"monitor":"eDP-1"},
                {"id":2,"name":"2","windows":1,"monitor":"eDP-1"},
                {"id":-98,"name":"special:s","windows":1,"monitor":"eDP-1"}]"#,
        )
        .unwrap();
        let items = items_from(&clients, &workspaces, &[]).items;
        let titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["News", "foot", "Workspace 1", "Workspace 2"]);

        let labels: Vec<_> = items[0].actions.iter().map(|a| a.label.as_str()).collect();
        assert!(labels.contains(&"Move to Workspace 2"));
        assert!(labels.contains(&"Move to Workspace 3"));
        assert!(!labels.contains(&"Move to Workspace 1"));
        assert!(labels.contains(&"Tile Window"));
        assert_eq!(items[3].subtitle, "1 window · eDP-1");
    }
}
