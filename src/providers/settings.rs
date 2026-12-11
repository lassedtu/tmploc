//! The settings view: common settings that Enter changes.
//!
//! Each setting has a list of values. Enter selects the next value and
//! writes it to `config.toml`. The file keeps its comments and its other
//! values (`toml_edit`). The settings that need typed text, such as
//! quicklinks and snippets, stay in the file.

use std::path::Path;

use crate::config::{self, Config};
use crate::search::rank::Query;
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// The values of a setting, as TOML literals.
#[derive(Clone, Copy)]
enum Kind {
    Bool,
    Choice(&'static [&'static str]),
}

struct Spec {
    /// `table.key` in the settings file.
    key: &'static str,
    title: &'static str,
    description: &'static str,
    kind: Kind,
    /// The current value as a TOML literal.
    get: fn(&Config) -> String,
}

fn b(v: bool) -> String {
    v.to_string()
}

fn s(v: &str) -> String {
    toml_edit::Value::from(v).to_string().trim().to_owned()
}

fn f(v: f64) -> String {
    format!("{v:?}")
}

const SPECS: &[Spec] = &[
    Spec {
        key: "theme.mode",
        title: "Theme mode",
        description: "Use the mode of the current theme, or always dark or light",
        kind: Kind::Choice(&["\"auto\"", "\"dark\"", "\"light\""]),
        get: |c| {
            s(match c.theme.mode {
                config::ThemeMode::Auto => "auto",
                config::ThemeMode::Dark => "dark",
                config::ThemeMode::Light => "light",
            })
        },
    },
    Spec {
        key: "theme.opacity",
        title: "Opacity",
        description: "1.0 is solid. Lower values let you see through the launcher",
        kind: Kind::Choice(&["1.0", "0.95", "0.9", "0.85"]),
        get: |c| f(c.theme.opacity),
    },
    Spec {
        key: "launcher.width",
        title: "Launcher width",
        description: "The width in pixels",
        kind: Kind::Choice(&["600", "680", "760", "840"]),
        get: |c| c.launcher.width.to_string(),
    },
    Spec {
        key: "launcher.height",
        title: "Launcher height",
        description: "The height in pixels",
        kind: Kind::Choice(&["380", "440", "520", "600"]),
        get: |c| c.launcher.height.to_string(),
    },
    Spec {
        key: "search.use_history",
        title: "Rank by usage",
        description: "Results that you use frequently and recently come first",
        kind: Kind::Bool,
        get: |c| b(c.search.use_history),
    },
    Spec {
        key: "search.recent_items",
        title: "Recent items",
        description: "The number of recent items in the empty launcher",
        kind: Kind::Choice(&["0", "4", "8", "12"]),
        get: |c| c.search.recent_items.to_string(),
    },
    Spec {
        key: "search.query_history",
        title: "Query history",
        description: "Keep past queries for Ctrl+Up and Ctrl+Down",
        kind: Kind::Bool,
        get: |c| b(c.search.query_history),
    },
    Spec {
        key: "providers.applications",
        title: "Applications",
        description: "Show installed applications",
        kind: Kind::Bool,
        get: |c| b(c.providers.applications),
    },
    Spec {
        key: "providers.files",
        title: "File search",
        description: "Search the files in your file search locations",
        kind: Kind::Bool,
        get: |c| b(c.providers.files),
    },
    Spec {
        key: "files.include_hidden",
        title: "Hidden files",
        description: "Include files and folders whose names start with a dot",
        kind: Kind::Bool,
        get: |c| b(c.files.include_hidden),
    },
    Spec {
        key: "providers.calculator",
        title: "Calculator",
        description: "Calculate queries such as 2 + 3 * 4",
        kind: Kind::Bool,
        get: |c| b(c.providers.calculator),
    },
    Spec {
        key: "providers.conversion",
        title: "Unit conversion",
        description: "Convert queries such as 10 km to mi",
        kind: Kind::Bool,
        get: |c| b(c.providers.conversion),
    },
    Spec {
        key: "providers.currency",
        title: "Currency conversion",
        description: "Convert queries such as 100 usd to eur. Downloads exchange rates",
        kind: Kind::Bool,
        get: |c| b(c.providers.currency),
    },
    Spec {
        key: "providers.color",
        title: "Color conversion",
        description: "Convert colors such as #ff8800 or rgb(255, 136, 0)",
        kind: Kind::Bool,
        get: |c| b(c.providers.color),
    },
    Spec {
        key: "currency.default",
        title: "Default currency",
        description: "The target currency if a query has none",
        kind: Kind::Choice(&[
            "\"\"", "\"USD\"", "\"EUR\"", "\"GBP\"", "\"DKK\"", "\"SEK\"", "\"NOK\"", "\"CHF\"",
            "\"JPY\"",
        ]),
        get: |c| s(&c.currency.default),
    },
    Spec {
        key: "providers.quicklinks",
        title: "Quicklinks",
        description: "Show the quicklinks from the settings file",
        kind: Kind::Bool,
        get: |c| b(c.providers.quicklinks),
    },
    Spec {
        key: "providers.commands",
        title: "tmploc commands",
        description: "Show commands such as Clear Usage History",
        kind: Kind::Bool,
        get: |c| b(c.providers.commands),
    },
    Spec {
        key: "providers.system",
        title: "System commands",
        description: "Lock, suspend, log out, reboot and shut down",
        kind: Kind::Bool,
        get: |c| b(c.providers.system),
    },
    Spec {
        key: "providers.windows",
        title: "Windows and workspaces",
        description: "Search open windows and workspaces (Hyprland)",
        kind: Kind::Bool,
        get: |c| b(c.providers.windows),
    },
    Spec {
        key: "providers.ssh",
        title: "SSH hosts",
        description: "Show the hosts in ~/.ssh/config",
        kind: Kind::Bool,
        get: |c| b(c.providers.ssh),
    },
    Spec {
        key: "providers.developer",
        title: "Developer utilities",
        description: "uuid, base64, sha256, url and Unix time queries",
        kind: Kind::Bool,
        get: |c| b(c.providers.developer),
    },
    Spec {
        key: "providers.web",
        title: "Web search",
        description: "Show a \"Search the web\" result at the end of the results",
        kind: Kind::Bool,
        get: |c| b(c.providers.web),
    },
    Spec {
        key: "web_search.engine",
        title: "Search engine",
        description: "The search engine of the web search result",
        kind: Kind::Choice(&[
            "\"duckduckgo\"",
            "\"google\"",
            "\"bing\"",
            "\"brave\"",
            "\"startpage\"",
            "\"kagi\"",
            "\"ecosia\"",
        ]),
        get: |c| s(&c.web_search.engine),
    },
    Spec {
        key: "extensions.enabled",
        title: "Extensions",
        description: "Load the extensions in ~/.config/tmploc/extensions",
        kind: Kind::Bool,
        get: |c| b(c.extensions.enabled),
    },
    Spec {
        key: "clipboard.enabled",
        title: "Clipboard history",
        description: "Keep a history of the text that you copy",
        kind: Kind::Bool,
        get: |c| b(c.clipboard.enabled),
    },
    Spec {
        key: "clipboard.retention_days",
        title: "Clipboard history days",
        description: "tmploc deletes clipboard entries that are older",
        kind: Kind::Choice(&["1", "7", "30"]),
        get: |c| c.clipboard.retention_days.to_string(),
    },
    Spec {
        key: "pomodoro.focus_minutes",
        title: "Focus session length",
        description: "The length of a focus session, in minutes",
        kind: Kind::Choice(&["15", "25", "45", "50", "90"]),
        get: |c| c.pomodoro.focus_minutes.to_string(),
    },
    Spec {
        key: "pomodoro.break_minutes",
        title: "Break length",
        description: "The length of a break, in minutes",
        kind: Kind::Choice(&["5", "10", "15"]),
        get: |c| c.pomodoro.break_minutes.to_string(),
    },
    Spec {
        key: "pomodoro.notify",
        title: "Timer notifications",
        description: "Show a notification when a focus session or a break ends",
        kind: Kind::Bool,
        get: |c| b(c.pomodoro.notify),
    },
    Spec {
        key: "updates.check",
        title: "Automatic update checks",
        description: "Look for a new release one time each day",
        kind: Kind::Bool,
        get: |c| b(c.updates.check),
    },
];

/// The text that the launcher shows for a value.
fn display(spec: &Spec, literal: &str) -> String {
    match literal {
        "true" => "On".into(),
        "false" => "Off".into(),
        "\"\"" if spec.key == "currency.default" => "From the locale".into(),
        other => {
            let text = other.trim_matches('"');
            let mut chars = text.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + chars.as_str()
            })
        }
    }
}

fn values(spec: &Spec) -> &'static [&'static str] {
    match spec.kind {
        Kind::Bool => &["true", "false"],
        Kind::Choice(values) => values,
    }
}

/// The value after `current`. A value that is not in the list goes to
/// the first value.
fn next_value(spec: &Spec, current: &str) -> &'static str {
    let values = values(spec);
    let same = |a: &str, b: &str| match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() < 1e-9,
        _ => a == b,
    };
    match values.iter().position(|v| same(v, current)) {
        Some(i) => values[(i + 1) % values.len()],
        None => values[0],
    }
}

fn find(key: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.key == key)
}

pub fn items(query: &str, config: &Config) -> Vec<Item> {
    let mut q = Query::new(query);
    SPECS
        .iter()
        .filter(|spec| {
            q.is_empty()
                || q.score(
                    spec.title,
                    &[spec.key.to_owned(), spec.description.to_owned()],
                )
                .is_some()
        })
        .map(|spec| {
            let current = (spec.get)(config);
            let next = next_value(spec, &current);
            let label = match spec.kind {
                Kind::Bool if current == "true" => "Turn Off".to_owned(),
                Kind::Bool => "Turn On".to_owned(),
                Kind::Choice(_) => format!("Change to {}", display(spec, next)),
            };
            Item {
                id: format!("setting:{}", spec.key),
                title: spec.title.into(),
                subtitle: format!("{} · {}", display(spec, &current), spec.description),
                icon: Icon::Named(match spec.kind {
                    Kind::Bool if current == "true" => "checkbox-checked-symbolic",
                    Kind::Bool => "checkbox-symbolic",
                    Kind::Choice(_) => "preferences-system",
                }),
                category: Category::Setting,
                keywords: vec![spec.key.into(), spec.description.into()],
                actions: vec![
                    Action::new(
                        label,
                        ActionKind::SetSetting(spec.key, Some(next.to_owned())),
                    ),
                    Action::new("Reset to Default", ActionKind::SetSetting(spec.key, None)),
                    Action::new(
                        "Open Settings File",
                        ActionKind::Builtin(crate::search::Builtin::OpenSettings),
                    ),
                ],
                track_usage: false,
                confirm: None,
                sensitive: false,
                section: "Settings",
            }
        })
        .collect()
}

/// Changes one value in the settings text. `None` removes the value, so
/// that the default applies. The result must be valid settings.
pub fn edit(text: &str, key: &str, literal: Option<&str>) -> Result<String, String> {
    if find(key).is_none() {
        return Err(format!(
            "'{key}' is not a setting that the launcher can change"
        ));
    }
    if let Err(e) = config::parse(text) {
        return Err(format!("Correct the settings file first: {e}"));
    }
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e| format!("Correct the settings file first: {e}"))?;
    let (table, name) = key
        .split_once('.')
        .ok_or_else(|| format!("'{key}' is not a setting name"))?;
    match literal {
        Some(literal) => {
            let value: toml_edit::Value = literal
                .parse()
                .map_err(|e| format!("'{literal}' is not a TOML value: {e}"))?;
            if !doc.contains_key(table) {
                doc[table] = toml_edit::table();
            }
            let table = doc[table]
                .as_table_like_mut()
                .ok_or_else(|| format!("'{table}' in the settings file is not a table"))?;
            table.insert(name, toml_edit::Item::Value(value));
        }
        None => {
            if let Some(table) = doc.get_mut(table).and_then(|t| t.as_table_like_mut()) {
                table.remove(name);
            }
        }
    }
    let new_text = doc.to_string();
    config::parse(&new_text).map_err(|e| format!("The new value is not valid: {e}"))?;
    Ok(new_text)
}

/// Changes one value in the settings file. If there is no file, tmploc
/// makes one from the template first.
pub fn write(path: &Path, key: &str, literal: Option<&str>) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => config::TEMPLATE.to_owned(),
        Err(e) => return Err(format!("Could not read the settings: {e}")),
    };
    let new_text = edit(&text, key, literal)?;
    let dir = path.parent().ok_or("The settings file has no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let temp = dir.join(format!(".config.toml.{}", std::process::id()));
    std::fs::write(&temp, new_text)
        .and_then(|()| std::fs::rename(&temp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            format!("Could not write the settings: {e}")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_keep_comments_and_other_values() {
        let text =
            "# My settings\n[launcher]\nwidth = 700 # wide\n\n[clipboard]\nenabled = false\n";
        let new = edit(text, "clipboard.enabled", Some("true")).unwrap();
        assert!(new.contains("# My settings"));
        assert!(new.contains("width = 700 # wide"));
        assert!(new.contains("enabled = true"));
        assert!(config::parse(&new).unwrap().clipboard.enabled);

        // A new table, then a reset.
        let new = edit(&new, "theme.mode", Some("\"light\"")).unwrap();
        assert_eq!(
            config::parse(&new).unwrap().theme.mode,
            config::ThemeMode::Light
        );
        let new = edit(&new, "theme.mode", None).unwrap();
        assert_eq!(
            config::parse(&new).unwrap().theme.mode,
            config::ThemeMode::Auto
        );
    }

    #[test]
    fn the_template_can_be_edited() {
        let new = edit(config::TEMPLATE, "providers.files", Some("false")).unwrap();
        assert!(!config::parse(&new).unwrap().providers.files);
    }

    #[test]
    fn bad_files_and_values_are_refused() {
        assert!(edit("[launcher\n", "clipboard.enabled", Some("true")).is_err());
        assert!(edit("", "launcher.width", Some("5")).is_err());
        assert!(edit("", "not.a.setting", Some("1")).is_err());
    }

    #[test]
    fn values_cycle() {
        let mode = find("theme.mode").unwrap();
        assert_eq!(next_value(mode, "\"auto\""), "\"dark\"");
        assert_eq!(next_value(mode, "\"light\""), "\"auto\"");
        let opacity = find("theme.opacity").unwrap();
        assert_eq!(next_value(opacity, &f(1.0)), "0.95");
        assert_eq!(next_value(opacity, "0.7"), "1.0");
        let enabled = find("clipboard.enabled").unwrap();
        assert_eq!(next_value(enabled, "false"), "true");
    }

    #[test]
    fn every_setting_matches_the_config() {
        // Each listed value must give valid settings.
        for spec in SPECS {
            for value in values(spec) {
                edit("", spec.key, Some(value))
                    .unwrap_or_else(|e| panic!("{} = {value}: {e}", spec.key));
            }
            // The default must be one of the values, so that Enter goes
            // to the next value and not back to the first one.
            let default = (spec.get)(&Config::default());
            let after_default = next_value(spec, &default);
            let list = values(spec);
            let index = list.iter().position(|v| *v == after_default).unwrap();
            let before = list[(index + list.len() - 1) % list.len()];
            assert_eq!(next_value(spec, before), after_default, "{}", spec.key);
            assert!(
                before == default || before.parse::<f64>().ok() == default.parse::<f64>().ok(),
                "{}: default {default} is not in the list",
                spec.key
            );
        }
        let items = items("clip", &Config::default());
        assert!(items.iter().any(|i| i.title == "Clipboard history"));
    }
}
