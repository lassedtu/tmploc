//! Built-in tmploc commands.

use crate::search::{Action, ActionKind, Builtin, Category, Icon, Item, View};

struct Spec {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static [&'static str],
    icon: &'static str,
    action: Kind,
    confirm: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Builtin(Builtin),
    View(View),
}

const COMMANDS: &[Spec] = &[
    Spec {
        id: "emoji",
        title: "Search Emoji",
        subtitle: "Find an emoji and copy it",
        keywords: &["emoji", "emoticon", "smiley", "symbols"],
        icon: "face-smile",
        action: Kind::View(View::Emoji),
        confirm: None,
    },
    Spec {
        id: "clipboard",
        title: "Clipboard History",
        subtitle: "Search the text that you copied",
        keywords: &["clipboard", "paste", "copied", "history"],
        icon: "edit-paste",
        action: Kind::View(View::Clipboard),
        confirm: None,
    },
    Spec {
        id: "snippets",
        title: "Search Snippets",
        subtitle: "Find a snippet and copy it",
        keywords: &["snippet", "text", "template"],
        icon: "text-x-generic",
        action: Kind::View(View::Snippets),
        confirm: None,
    },
    Spec {
        id: "notes",
        title: "Search Notes",
        subtitle: "Find a quick note, or add one",
        keywords: &["note", "notes", "memo", "write"],
        icon: "accessories-text-editor",
        action: Kind::View(View::Notes),
        confirm: None,
    },
    Spec {
        id: "pick-color",
        title: "Pick Color",
        subtitle: "Pick a color from the screen",
        keywords: &["color", "colour", "picker", "eyedropper", "hex"],
        icon: "color-select",
        action: Kind::Builtin(Builtin::PickColor),
        confirm: None,
    },
    Spec {
        id: "processes",
        title: "Manage Processes",
        subtitle: "Find a running program and stop it",
        keywords: &["process", "kill", "task manager", "quit", "pid"],
        icon: "utilities-system-monitor",
        action: Kind::View(View::Processes),
        confirm: None,
    },
    Spec {
        id: "diagnostics",
        title: "Show Diagnostics",
        subtitle: "Show the status of tmploc and copy a report",
        keywords: &["status", "debug", "log", "problem", "health"],
        icon: "dialog-information",
        action: Kind::View(View::Diagnostics),
        confirm: None,
    },
    Spec {
        id: "settings-view",
        title: "tmploc Settings",
        subtitle: "Change common settings",
        keywords: &["settings", "preferences", "options", "configure"],
        icon: "preferences-system",
        action: Kind::View(View::Settings),
        confirm: None,
    },
    Spec {
        id: "settings",
        title: "Open tmploc Settings File",
        subtitle: "Edit ~/.config/tmploc/config.toml",
        keywords: &["config", "preferences", "configure"],
        icon: "preferences-system",
        action: Kind::Builtin(Builtin::OpenSettings),
        confirm: None,
    },
    Spec {
        id: "reload",
        title: "Reload tmploc",
        subtitle: "Read the settings, the theme and the applications again",
        keywords: &["refresh", "restart"],
        icon: "view-refresh",
        action: Kind::Builtin(Builtin::Reload),
        confirm: None,
    },
    Spec {
        id: "reindex",
        title: "Rebuild File Index",
        subtitle: "Scan the file search locations again",
        keywords: &["files", "index", "rescan"],
        icon: "system-search",
        action: Kind::Builtin(Builtin::RebuildFileIndex),
        confirm: None,
    },
    Spec {
        id: "clear-history",
        title: "Clear Usage History",
        subtitle: "Forget recent items and past queries",
        keywords: &["recent", "frequent", "forget", "privacy"],
        icon: "edit-clear-all",
        action: Kind::Builtin(Builtin::ClearHistory),
        confirm: Some("Push Enter again to clear the history"),
    },
    Spec {
        id: "clear-clipboard",
        title: "Clear Clipboard History",
        subtitle: "Delete all saved clipboard entries",
        keywords: &["clipboard", "forget", "privacy", "delete"],
        icon: "edit-clear-all",
        action: Kind::Builtin(Builtin::ClearClipboard),
        confirm: Some("Push Enter again to delete the clipboard history"),
    },
    Spec {
        id: "update",
        title: "Update tmploc",
        subtitle: "Look for a new release of tmploc",
        keywords: &["update", "upgrade", "version", "release"],
        icon: "system-software-update",
        action: Kind::Builtin(Builtin::CheckUpdate),
        confirm: None,
    },
    Spec {
        id: "quit",
        title: "Quit tmploc",
        subtitle: "Stop the background process",
        keywords: &["exit", "stop", "daemon"],
        icon: "application-exit",
        action: Kind::Builtin(Builtin::Quit),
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
            actions: vec![match spec.action {
                Kind::Builtin(b) => Action::new("Run", ActionKind::Builtin(b)),
                Kind::View(v) => Action::new("Open", ActionKind::OpenView(v)),
            }],
            track_usage: spec.confirm.is_none() && spec.action != Kind::Builtin(Builtin::Quit),
            confirm: spec.confirm.map(String::from),
            sensitive: false,
            section: "",
        })
        .collect()
}
