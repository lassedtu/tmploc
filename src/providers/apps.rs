//! Installed applications, from XDG desktop entries.
//!
//! GIO reads the standard application directories, applies `Hidden`,
//! `NoDisplay`, `OnlyShowIn` and `NotShowIn`, and launches entries with
//! the correct field-code handling. No shell command strings are built.

use std::collections::HashSet;

use gtk4::gio;
use gtk4::gio::prelude::*;

use crate::search::{Action, ActionKind, Category, Icon, Item};

pub fn id_for(app_id: &str) -> String {
    format!("app:{app_id}")
}

pub fn discover() -> Vec<Item> {
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for info in gio::AppInfo::all() {
        let Ok(desktop) = info.downcast::<gio_unix::DesktopAppInfo>() else {
            continue;
        };
        if !desktop.should_show() {
            continue;
        }
        let Some(app_id) = desktop.id() else { continue };
        let name = desktop.display_name().to_string();
        // Two entries with the same id or the same name and command are
        // duplicates (for example a copy in ~/.local/share/applications).
        let exec_key = format!(
            "{name}\0{}",
            desktop.executable().unwrap_or_default().display()
        );
        if !seen.insert(app_id.to_string()) || !seen.insert(exec_key) {
            continue;
        }
        items.push(to_item(&desktop, &app_id, name));
    }
    items.sort_by_key(|item| item.title.to_lowercase());
    tracing::info!("found {} applications", items.len());
    items
}

fn to_item(desktop: &gio_unix::DesktopAppInfo, app_id: &str, name: String) -> Item {
    let mut keywords: Vec<String> = desktop.keywords().iter().map(ToString::to_string).collect();
    if let Some(generic) = desktop.generic_name() {
        keywords.push(generic.to_string());
    }
    if let Some(exe) = desktop
        .executable()
        .as_deref()
        .and_then(std::path::Path::file_name)
    {
        keywords.push(exe.to_string_lossy().into_owned());
    }
    let stem = app_id.trim_end_matches(".desktop");
    if let Some(last) = stem.rsplit('.').next() {
        keywords.push(last.to_owned());
    }
    keywords.retain(|k| !k.is_empty() && !k.eq_ignore_ascii_case(&name));
    keywords.dedup();

    let subtitle = desktop
        .description()
        .map(|d| d.to_string())
        .or_else(|| desktop.generic_name().map(|g| g.to_string()))
        .unwrap_or_default();

    let icon = desktop
        .icon()
        .map_or(Icon::Named("application-x-executable"), Icon::Gio);

    Item {
        id: id_for(app_id),
        title: name,
        subtitle,
        icon,
        category: Category::Application,
        keywords,
        actions: vec![Action::new("Open", ActionKind::LaunchApp(desktop.clone()))],
        track_usage: true,
        confirm: None,
        section: "",
    }
}
