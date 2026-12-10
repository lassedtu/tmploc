//! The shared result model and the search coordinator.
//!
//! Providers turn a query into [`Item`]s. Each item carries its own
//! actions; the first action is the primary action (Enter).

pub mod rank;

use std::path::PathBuf;

use gtk4::gio;

use crate::storage::UserData;

/// How an item draws its icon.
#[derive(Clone, Debug)]
pub enum Icon {
    Gio(gio::Icon),
    Named(&'static str),
    /// A character drawn as the icon, for example an emoji.
    Text(String),
    /// A color swatch (red, green, blue).
    Color(u8, u8, u8),
}

/// The order breaks ties between results with the same score.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Calculator,
    Conversion,
    Application,
    Window,
    Quicklink,
    Script,
    Snippet,
    System,
    Command,
    Workspace,
    Folder,
    File,
    Emoji,
    Clipboard,
    Process,
    Setting,
    Color,
    Note,
    Ssh,
    Developer,
    Extension,
    Web,
}

impl Category {
    /// Calculator and conversion results show a large result title.
    pub fn is_answer(self) -> bool {
        matches!(self, Self::Calculator | Self::Conversion)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Calculator => "Calculator",
            Self::Conversion => "Conversion",
            Self::Application => "Application",
            Self::Quicklink => "Quicklink",
            Self::Command => "Command",
            Self::Folder => "Folder",
            Self::File => "File",
            Self::Emoji => "Emoji",
            Self::Clipboard => "Clipboard",
            Self::Process => "Process",
            Self::Setting => "Setting",
            Self::Color => "Color",
            Self::Note => "Note",
            Self::Ssh => "SSH",
            Self::Developer => "Developer",
            Self::Web => "Web",
            Self::Extension => "Extension",
            Self::Snippet => "Snippet",
            Self::Script => "Script",
            Self::System => "System",
            Self::Window => "Window",
            Self::Workspace => "Workspace",
        }
    }
}

/// A view of the launcher. The main view searches everything; the other
/// views search one kind of item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Main,
    Emoji,
    Clipboard,
    Snippets,
    Processes,
    Diagnostics,
    Settings,
    Notes,
    System,
}

impl View {
    /// The label left of the search field. The main view has none.
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Main => None,
            Self::Emoji => Some("Emoji"),
            Self::Clipboard => Some("Clipboard"),
            Self::Snippets => Some("Snippets"),
            Self::Processes => Some("Processes"),
            Self::Diagnostics => Some("Diagnostics"),
            Self::Settings => Some("Settings"),
            Self::Notes => Some("Notes"),
            Self::System => Some("System"),
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Main => "Search applications, files, commands…",
            Self::Emoji => "Search emoji by name or :shortcode:",
            Self::Clipboard => "Search the clipboard history",
            Self::Snippets => "Search snippets",
            Self::Processes => "Search processes by name, PID or command",
            Self::Diagnostics => "Search the diagnostics",
            Self::Settings => "Search settings",
            Self::Notes => "Search notes, or type a new note",
            Self::System => "Search system information",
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
    ClearClipboard,
    PickColor,
    FormatJson,
    MinifyJson,
    StartFocus,
    StartBreak,
    PauseTimer,
    ResumeTimer,
    StopTimer,
    CheckUpdate,
    InstallUpdate,
    SkipUpdate,
    Quit,
}

#[derive(Clone, Debug)]
pub enum ActionKind {
    LaunchApp(gio_unix::DesktopAppInfo),
    /// An action from the desktop file, for example "new-private-window".
    LaunchAppAction(gio_unix::DesktopAppInfo, String),
    OpenUri(String),
    OpenPath(PathBuf),
    /// Opens the directory that holds the path.
    RevealPath(PathBuf),
    Copy(String),
    Builtin(Builtin),
    /// Switches the launcher to another view.
    OpenView(View),
    /// Removes the item from the usage history.
    Forget(String),
    AddFavorite(String),
    RemoveFavorite(String),
    /// Moves a favorite up (-1) or down (1).
    MoveFavorite(String, i64),
    /// Deletes one clipboard history entry.
    DeleteClip(String),
    /// Copies a snippet after its placeholders are filled in.
    CopySnippet(String),
    RunScript(crate::providers::scripts::Run),
    /// Puts this text in the search field.
    SetQuery(String),
    /// A window or workspace operation (Hyprland).
    Window(crate::hyprland::Op),
    /// Writes a setting: the key and a TOML literal (`None`: the default).
    SetSetting(&'static str, Option<String>),
    /// Saves a new quick note.
    AddNote(String),
    DeleteNote(std::path::PathBuf),
    /// Sends a signal to a process.
    Signal(u32, crate::providers::processes::Signal),
}

#[derive(Clone, Debug)]
pub struct Action {
    pub label: String,
    /// Shown next to the action, for example "Ctrl+C".
    pub shortcut: Option<&'static str>,
    pub kind: ActionKind,
    /// If set, the action needs a second Enter. The text tells why.
    pub confirm: Option<String>,
}

impl Action {
    pub fn new(label: impl Into<String>, kind: ActionKind) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            kind,
            confirm: None,
        }
    }

    pub fn with_confirm(mut self, message: impl Into<String>) -> Self {
        self.confirm = Some(message.into());
        self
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
    /// The item holds private text (for example a clipboard entry). The
    /// query that found it is not saved in the query history.
    pub sensitive: bool,
    /// The section heading in the list, set by the view that shows the
    /// item (for example "Recent" or "Files").
    pub section: &'static str,
}

impl Item {
    pub fn primary(&self) -> Option<&Action> {
        self.actions.first()
    }

    /// The text of an [`Icon::Text`] icon.
    #[cfg(test)]
    pub fn icon_text(&self) -> Option<&str> {
        match &self.icon {
            Icon::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Adds the favorite and history actions to items that can have them.
pub fn add_user_actions(item: &mut Item, user: &UserData) {
    if !item.track_usage {
        return;
    }
    let id = item.id.clone();
    if user.is_favorite(&id) {
        item.actions.push(
            Action::new(
                "Remove from Favorites",
                ActionKind::RemoveFavorite(id.clone()),
            )
            .with_shortcut("Ctrl+Shift+F"),
        );
        if item.section == "Favorites" {
            item.actions.push(
                Action::new("Move Up", ActionKind::MoveFavorite(id.clone(), -1))
                    .with_shortcut("Ctrl+Shift+Up"),
            );
            item.actions.push(
                Action::new("Move Down", ActionKind::MoveFavorite(id.clone(), 1))
                    .with_shortcut("Ctrl+Shift+Down"),
            );
        }
    } else {
        item.actions.push(
            Action::new("Add to Favorites", ActionKind::AddFavorite(id.clone()))
                .with_shortcut("Ctrl+Shift+F"),
        );
    }
    if user.usage.contains_key(&id) {
        item.actions
            .push(Action::new("Remove from Recent", ActionKind::Forget(id)));
    }
}
