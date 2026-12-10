//! Search providers and the catalog that combines them.
//!
//! Applications, commands and quicklinks are small lists, so they are
//! matched on the GTK thread in well under a frame. Files are matched on
//! a worker thread (see [`files`]).

pub mod apps;
pub mod calculator;
pub mod clipboard;
pub mod color;
pub mod commands;
pub mod currency;
pub mod devtools;
pub mod diagnostics;
pub mod emoji;
pub mod extensions;
pub mod files;
pub mod notes;
pub mod processes;
pub mod quicklinks;
pub mod scripts;
pub mod settings;
pub mod snippets;
pub mod ssh;
pub mod sysinfo;
pub mod system;
pub mod units;
pub mod web;
pub mod windows;

use std::path::Path;

use gtk4::gio;

use crate::config::Config;
use crate::paths;
use crate::search::rank::{self, Query};
use crate::search::{self, Action, ActionKind, Category, Icon, Item};
use crate::storage::UserData;

const SWITCH_LABEL: &str = "Switch to Open Window";

#[derive(Default)]
pub struct Catalog {
    pub apps: Vec<Item>,
    pub commands: Vec<Item>,
    pub quicklinks: Vec<Item>,
    pub snippets: Vec<Item>,
    pub scripts: Vec<Item>,
    pub system: Vec<Item>,
    pub ssh: Vec<Item>,
    /// The loaded extensions and the errors.
    pub extensions: extensions::Loaded,
    pub extension_commands: Vec<Item>,
    /// Open windows and workspaces. Read again each time the launcher opens.
    pub windows: Vec<Item>,
    script_configs: Vec<crate::config::Script>,
}

impl Catalog {
    pub fn load(config: &Config) -> Self {
        Self {
            apps: if config.providers.applications {
                let mut apps = apps::discover();
                apps::apply_aliases(&mut apps, &config.aliases);
                apps
            } else {
                Vec::new()
            },
            commands: if config.providers.commands {
                commands::items()
            } else {
                Vec::new()
            },
            quicklinks: if config.providers.quicklinks {
                quicklinks::items(&config.quicklinks)
            } else {
                Vec::new()
            },
            snippets: snippets::items(&config.snippets),
            scripts: scripts::items(&config.scripts),
            system: if config.providers.system {
                system::items()
            } else {
                Vec::new()
            },
            windows: Vec::new(),
            ssh: if config.providers.ssh {
                ssh::items(&ssh::load())
            } else {
                Vec::new()
            },
            script_configs: Vec::new(),
            extensions: extensions::Loaded::default(),
            extension_commands: Vec::new(),
        }
        .with_extensions(config)
    }

    fn with_extensions(mut self, config: &Config) -> Self {
        self.script_configs.clone_from(&config.scripts);
        if config.extensions.enabled {
            self.extensions = extensions::load(&extensions::dir(), &config.extensions.disabled);
            self.extension_commands = extensions::command_items(&self.extensions.extensions);
            self.script_configs
                .extend(extensions::query_scripts(&self.extensions.extensions));
        }
        self
    }

    fn all(&self) -> impl Iterator<Item = &Item> {
        self.apps
            .iter()
            .chain(&self.windows)
            .chain(&self.quicklinks)
            .chain(&self.scripts)
            .chain(&self.snippets)
            .chain(&self.system)
            .chain(&self.ssh)
            .chain(&self.extension_commands)
            .chain(&self.commands)
    }

    /// Finds an item by its id. File ids are built on demand, if the file
    /// still exists.
    /// Reads the open windows and workspaces again.
    ///
    /// An application with an open window gets a "Switch to Open Window"
    /// action.
    pub fn refresh_windows(&mut self, config: &Config) {
        let loaded = if config.providers.windows {
            windows::load(&self.apps)
        } else {
            windows::Loaded::default()
        };
        self.windows = loaded.items;
        for app in &mut self.apps {
            app.actions.retain(|a| a.label != SWITCH_LABEL);
            if let Some((_, address)) = loaded.open_apps.iter().find(|(id, _)| *id == app.id) {
                let action = Action::new(
                    SWITCH_LABEL,
                    ActionKind::Window(crate::hyprland::Op::FocusWindow(address.clone())),
                )
                .with_shortcut("Ctrl+Enter");
                app.actions.insert(1.min(app.actions.len()), action);
            }
        }
    }

    pub fn find(&self, id: &str) -> Option<Item> {
        if let Some(path) = id.strip_prefix("file:") {
            let path = Path::new(path);
            return path
                .symlink_metadata()
                .ok()
                .map(|m| file_item(path, m.is_dir()));
        }
        self.all().find(|item| item.id == id).cloned()
    }

    /// The results for a query, without files.
    pub fn search(&self, query: &str, config: &Config, user: &UserData) -> Vec<Item> {
        let mut results = Vec::new();
        if config.providers.calculator
            && let Some(mut item) = calculator_item(query)
        {
            item.section = "Calculator";
            results.push(item);
        }
        if config.providers.conversion
            && let Some(mut item) = conversion_item(query)
        {
            item.section = "Conversion";
            results.push(item);
        }
        if let Some(item) = notes::add_item(query) {
            results.push(item);
        }
        if config.providers.developer {
            results.extend(devtools::items(query));
        }
        if config.providers.color {
            results.extend(color::items(query));
        }
        for mut item in scripts::query_items(&self.script_configs, query) {
            item.section = "Results";
            results.push(item);
        }

        let mut q = Query::new(query);
        let now = crate::storage::now();
        let history_for_rank = if config.search.use_history {
            Some(&user.usage)
        } else {
            None
        };
        let mut scored: Vec<(rank::RankKey, &Item)> = self
            .all()
            .filter_map(|item| {
                let m = q.score(&item.title, &item.keywords)?;
                let usage = history_for_rank.and_then(|h| h.get(&item.id));
                Some((
                    rank::rank_key(m, item.category, &item.title, usage, now),
                    item,
                ))
            })
            .collect();
        scored.sort_by(|a, b| a.0.cmp(&b.0));
        results.extend(scored.into_iter().map(|(_, item)| {
            let mut item = item.clone();
            item.section = "Results";
            search::add_user_actions(&mut item, user);
            item
        }));
        results
    }

    /// The results for an empty query: favorites, recent items, then
    /// quicklinks and commands. Items are not repeated.
    pub fn empty_view(&self, config: &Config, user: &UserData) -> Vec<Item> {
        let mut results: Vec<Item> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for id in &user.favorites {
            if let Some(mut item) = self.find(id) {
                item.section = "Favorites";
                search::add_user_actions(&mut item, user);
                seen.insert(item.id.clone());
                results.push(item);
            }
        }
        if config.search.use_history {
            let mut recent = 0;
            for id in rank::recent_order(&user.usage) {
                if recent >= config.search.recent_items {
                    break;
                }
                if seen.contains(&id) {
                    continue;
                }
                if let Some(mut item) = self.find(&id) {
                    if !config.providers.files && item.id.starts_with("file:") {
                        continue;
                    }
                    item.section = "Recent";
                    search::add_user_actions(&mut item, user);
                    seen.insert(item.id.clone());
                    results.push(item);
                    recent += 1;
                }
            }
        }
        for (section, items) in [
            ("Quicklinks", &self.quicklinks),
            ("Commands", &self.commands),
        ] {
            for item in items {
                if seen.insert(item.id.clone()) {
                    let mut item = item.clone();
                    item.section = section;
                    results.push(item);
                }
            }
        }
        results
    }
}

pub fn calculator_item(query: &str) -> Option<Item> {
    let query = query.trim();
    if !calculator::looks_like_math(query) {
        return None;
    }
    let (title, subtitle, actions) = match calculator::evaluate(query) {
        Ok(value) => {
            let text = calculator::format(value);
            (
                text.clone(),
                format!("{query} ="),
                vec![
                    Action::new("Copy Result", ActionKind::Copy(text)),
                    Action::new("Copy Expression", ActionKind::Copy(query.to_owned())),
                ],
            )
        }
        Err(error) => (
            "Cannot calculate".to_owned(),
            format!("{query}: {error}"),
            Vec::new(),
        ),
    };
    Some(Item {
        id: "calc".into(),
        title,
        subtitle,
        icon: Icon::Named("accessories-calculator"),
        category: Category::Calculator,
        keywords: Vec::new(),
        actions,
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "",
    })
}

pub fn conversion_item(query: &str) -> Option<Item> {
    let conversion = units::parse(query)?;
    let result = conversion.result_text();
    let number = units::format_number(conversion.result);
    Some(Item {
        id: "conversion".into(),
        title: result.clone(),
        subtitle: format!("{} =", conversion.input_text()),
        icon: Icon::Named("accessories-calculator"),
        category: Category::Conversion,
        keywords: Vec::new(),
        actions: vec![
            Action::new("Copy Result", ActionKind::Copy(result)),
            Action::new("Copy Number", ActionKind::Copy(number)),
        ],
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "",
    })
}

pub fn file_item(path: &Path, is_dir: bool) -> Item {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let parent = path.parent().map(paths::display).unwrap_or_default();
    let icon = if is_dir {
        Icon::Named("folder")
    } else {
        let (content_type, _) = gio::content_type_guess(Some(path), None);
        Icon::Gio(gio::content_type_get_icon(&content_type))
    };
    Item {
        id: format!("file:{}", path.display()),
        title: name,
        subtitle: parent,
        icon,
        category: if is_dir {
            Category::Folder
        } else {
            Category::File
        },
        keywords: Vec::new(),
        actions: vec![
            Action::new("Open", ActionKind::OpenPath(path.to_owned())),
            Action::new("Show in Folder", ActionKind::RevealPath(path.to_owned())),
            Action::new("Copy Path", ActionKind::Copy(path.display().to_string()))
                .with_shortcut("Ctrl+C"),
        ],
        track_usage: true,
        confirm: None,
        sensitive: false,
        section: "",
    }
}
