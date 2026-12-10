//! The shared result model and the search coordinator.
//!
//! Providers turn a query into [`Item`]s. Each item carries its own
//! actions; the first action is the primary action (Enter).

pub mod rank;

use std::collections::HashMap;
use std::path::PathBuf;

use gtk4::gio;

use crate::storage::Usage;

/// How an item draws its icon.
#[derive(Clone, Debug)]
pub enum Icon {
    Gio(gio::Icon),
    Named(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Calculator,
    Application,
    Quicklink,
    Command,
    Folder,
    File,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Self::Calculator => "Calculator",
            Self::Application => "Application",
            Self::Quicklink => "Quicklink",
            Self::Command => "Command",
            Self::Folder => "Folder",
            Self::File => "File",
        }
    }
}

/// A built-in tmploc command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    OpenSettings,
    Reload,
    RebuildFileIndex,
    ClearHistory,
    Quit,
}

#[derive(Clone, Debug)]
pub enum ActionKind {
    LaunchApp(gio_unix::DesktopAppInfo),
    OpenUri(String),
    OpenPath(PathBuf),
    /// Opens the directory that holds the path.
    RevealPath(PathBuf),
    Copy(String),
    Builtin(Builtin),
    /// Removes the item from the usage history.
    Forget(String),
}

#[derive(Clone, Debug)]
pub struct Action {
    pub label: String,
    /// Shown next to the action, for example "Ctrl+C".
    pub shortcut: Option<&'static str>,
    pub kind: ActionKind,
}

impl Action {
    pub fn new(label: impl Into<String>, kind: ActionKind) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            kind,
        }
    }

    pub fn with_shortcut(mut self, shortcut: &'static str) -> Self {
        self.shortcut = Some(shortcut);
        self
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    /// Stable identity, for example `app:firefox.desktop`.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Icon,
    pub category: Category,
    /// Extra text to match, for example aliases and keywords.
    pub keywords: Vec<String>,
    /// The first action is the primary action.
    pub actions: Vec<Action>,
    /// Record use in the history when the primary action runs.
    pub track_usage: bool,
    /// Ask for a second Enter before the primary action runs.
    pub confirm: Option<String>,
    /// The section heading in the list, set by the view that shows the
    /// item (for example "Recent" or "Files").
    pub section: &'static str,
}

impl Item {
    pub fn primary(&self) -> Option<&Action> {
        self.actions.first()
    }
}

/// Adds the "Remove from Recent" action to items that are in the history.
pub fn add_forget_action(item: &mut Item, history: &HashMap<String, Usage>) {
    if item.track_usage && history.contains_key(&item.id) {
        item.actions.push(Action::new(
            "Remove from Recent",
            ActionKind::Forget(item.id.clone()),
        ));
    }
}
