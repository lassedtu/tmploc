//! Built-in tmploc commands.

use crate::search::{Action, ActionKind, Builtin, Category, Icon, Item};

struct Spec {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static [&'static str],
    icon: &'static str,
    builtin: Builtin,
    confirm: Option<&'static str>,
}

const COMMANDS: &[Spec] = &[
    Spec {
        id: "settings",
        title: "Open tmploc Settings",
        subtitle: "Edit ~/.config/tmploc/config.toml",
        keywords: &["config", "preferences", "configure"],
        icon: "preferences-system",
        builtin: Builtin::OpenSettings,
        confirm: None,
    },
    Spec {
        id: "reload",
        title: "Reload tmploc",
        subtitle: "Read the settings, the theme and the applications again",
        keywords: &["refresh", "restart"],
        icon: "view-refresh",
        builtin: Builtin::Reload,
        confirm: None,
    },
    Spec {
        id: "reindex",
        title: "Rebuild File Index",
        subtitle: "Scan the file search locations again",
        keywords: &["files", "index", "rescan"],
        icon: "system-search",
        builtin: Builtin::RebuildFileIndex,
        confirm: None,
    },
    Spec {
        id: "clear-history",
        title: "Clear Usage History",
        subtitle: "Forget recent items and past queries",
        keywords: &["recent", "frequent", "forget", "privacy"],
        icon: "edit-clear-all",
        builtin: Builtin::ClearHistory,
        confirm: Some("Push Enter again to clear the history"),
    },
    Spec {
        id: "quit",
        title: "Quit tmploc",
        subtitle: "Stop the background process",
        keywords: &["exit", "stop", "daemon"],
        icon: "application-exit",
        builtin: Builtin::Quit,
        confirm: None,
    },
];

pub fn items() -> Vec<Item> {
    COMMANDS
        .iter()
        .map(|spec| Item {
            id: format!("cmd:{}", spec.id),
            title: spec.title.into(),
            subtitle: spec.subtitle.into(),
            icon: Icon::Named(spec.icon),
            category: Category::Command,
            keywords: spec.keywords.iter().map(|k| (*k).to_owned()).collect(),
            actions: vec![Action::new("Run", ActionKind::Builtin(spec.builtin))],
            track_usage: spec.confirm.is_none() && spec.builtin != Builtin::Quit,
            confirm: spec.confirm.map(String::from),
            sensitive: false,
            section: "",
        })
        .collect()
}
