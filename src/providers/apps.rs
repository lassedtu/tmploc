//! Installed applications, from XDG desktop entries.
//!
//! GIO reads the standard application directories, applies `Hidden`,
//! `NoDisplay`, `OnlyShowIn` and `NotShowIn`, and launches entries with
//! the correct field-code handling. No shell command strings are built.

use std::collections::{BTreeMap, HashSet};

use gtk4::gio;
use gtk4::gio::prelude::*;

use crate::search::{Action, ActionKind, Category, Icon, Item};

pub fn id_for(app_id: &str) -> String {
    format!("app:{app_id}")
}

/// Adds the configured aliases to the application items. A key matches
/// the application name or the desktop id, with or without `.desktop`,
/// without regard to case.
pub fn apply_aliases(items: &mut [Item], aliases: &BTreeMap<String, Vec<String>>) {
    if aliases.is_empty() {
        return;
    }
    let mut used = HashSet::new();
    for item in items.iter_mut() {
        let desktop_id = item.id.trim_start_matches("app:");
        let stem = desktop_id.trim_end_matches(".desktop");
        for (key, names) in aliases {
            let key_l = key.to_lowercase();
            let matches = key_l == item.title.to_lowercase()
                || key_l == desktop_id.to_lowercase()
                || key_l == stem.to_lowercase()
                || stem.to_lowercase().rsplit('.').next() == Some(key_l.as_str());
            if matches {
                used.insert(key.as_str());
                for name in names {
                    if !item.keywords.contains(name) {
                        item.keywords.insert(0, name.clone());
                    }
                }
            }
        }
    }
    for key in aliases.keys() {
        if !used.contains(key.as_str()) {
            tracing::warn!("aliases: no application matches '{key}'");
        }
    }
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

/// "Open", then the actions that the desktop file gives, for example
/// "New Private Window". Applications without actions get only "Open".
fn app_actions(desktop: &gio_unix::DesktopAppInfo) -> Vec<Action> {
    let mut actions = vec![Action::new("Open", ActionKind::LaunchApp(desktop.clone()))];
    for name in desktop.list_actions() {
        let label = desktop.action_name(&name);
        if label.trim().is_empty() {
            continue;
        }
        actions.push(Action::new(
            label.as_str(),
            ActionKind::LaunchAppAction(desktop.clone(), name.to_string()),
        ));
    }
    actions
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
        actions: app_actions(desktop),
        track_usage: true,
        confirm: None,
        sensitive: false,
        section: "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{Category, Icon};

    fn app(id: &str, title: &str) -> Item {
        Item {
            id: id_for(id),
            title: title.into(),
            subtitle: String::new(),
            icon: Icon::Named("x"),
            category: Category::Application,
            keywords: Vec::new(),
            actions: Vec::new(),
            track_usage: true,
            confirm: None,
            sensitive: false,
            section: "",
        }
    }

    #[test]
    fn aliases_match_name_or_desktop_id() {
        let mut items = vec![
            app("org.mozilla.firefox.desktop", "Firefox"),
            app("org.gnome.Nautilus.desktop", "Files"),
            app("foot.desktop", "Foot"),
        ];
        let mut aliases = BTreeMap::new();
        aliases.insert("FIREFOX".to_owned(), vec!["ff".to_owned()]);
        aliases.insert("org.gnome.Nautilus".to_owned(), vec!["fm".to_owned()]);
        aliases.insert("foot.desktop".to_owned(), vec!["t".to_owned()]);
        aliases.insert("nothing".to_owned(), vec!["x".to_owned()]);
        apply_aliases(&mut items, &aliases);
        assert_eq!(items[0].keywords, ["ff"]);
        assert_eq!(items[1].keywords, ["fm"]);
        assert_eq!(items[2].keywords, ["t"]);
    }
}
