//! User-defined commands (`[[commands]]` in the settings).
//!
//! A command is a program and its arguments. No shell is used, so text
//! that the user types is never read as shell syntax. An argument can
//! contain `{query}`; tmploc puts the text after the alias there, as part
//! of that one argument.

use std::path::PathBuf;

use crate::config::{Script, ScriptOutput};
use crate::paths;
use crate::search::{Action, ActionKind, Category, Icon, Item};

pub const PLACEHOLDER: &str = "{query}";

/// Everything that is necessary to run a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub title: String,
    pub argv: Vec<String>,
    pub cwd: PathBuf,
    pub terminal: bool,
    pub output: ScriptOutput,
}

fn needs_query(script: &Script) -> bool {
    script.command.iter().any(|a| a.contains(PLACEHOLDER))
}

/// The words that start an argument query: the aliases, or else the
/// title in lower case.
fn triggers(script: &Script) -> Vec<String> {
    if script.aliases.is_empty() {
        vec![script.title.to_lowercase()]
    } else {
        script.aliases.iter().map(|a| a.to_lowercase()).collect()
    }
}

fn run_for(script: &Script, query: &str) -> Run {
    Run {
        title: script.title.clone(),
        argv: script
            .command
            .iter()
            .map(|a| a.replace(PLACEHOLDER, query))
            .collect(),
        cwd: script
            .cwd
            .as_deref()
            .map_or_else(|| paths::expand_tilde("~"), paths::expand_tilde),
        terminal: script.terminal,
        output: script.output,
    }
}

fn subtitle(script: &Script) -> String {
    let mut text = script.command.join(" ");
    if script.terminal {
        text.push_str("  (terminal)");
    }
    text
}

fn base_item(script: &Script, index: usize) -> Item {
    Item {
        id: format!("script:{index}:{}", script.title),
        title: script.title.clone(),
        subtitle: subtitle(script),
        icon: Icon::Named(if script.terminal {
            "utilities-terminal"
        } else {
            "system-run"
        }),
        category: Category::Script,
        keywords: script.aliases.clone(),
        actions: Vec::new(),
        track_usage: true,
        confirm: script
            .confirm
            .then(|| format!("Push Enter again to run {}", script.title)),
        sensitive: false,
        section: "",
    }
}

/// The items for the catalog. A command that needs a query fills the
/// search field with its alias when you select it.
pub fn items(scripts: &[Script]) -> Vec<Item> {
    scripts
        .iter()
        .enumerate()
        .map(|(i, script)| {
            let mut item = base_item(script, i);
            item.actions = if needs_query(script) {
                let trigger = triggers(script).remove(0);
                vec![Action::new(
                    "Type the Argument",
                    ActionKind::SetQuery(format!("{trigger} ")),
                )]
            } else {
                vec![Action::new(
                    "Run",
                    ActionKind::RunScript(run_for(script, "")),
                )]
            };
            item
        })
        .collect()
}

/// Items for queries like `gh tmploc`: a command with `{query}` whose
/// alias starts the query, with the rest as the argument.
pub fn query_items(scripts: &[Script], query: &str) -> Vec<Item> {
    let lower = query.trim_start().to_lowercase();
    let mut results = Vec::new();
    for (i, script) in scripts.iter().enumerate() {
        if !needs_query(script) {
            continue;
        }
        for trigger in triggers(script) {
            let Some(rest) = lower.strip_prefix(&format!("{trigger} ")) else {
                continue;
            };
            // Keep the case of the original text.
            let start = query.trim_start().len() - rest.len();
            let argument = query.trim_start()[start..].trim();
            if argument.is_empty() {
                continue;
            }
            let mut item = base_item(script, i);
            item.id = format!("{}:query", item.id);
            item.title = format!("{}: {argument}", script.title);
            item.actions = vec![Action::new(
                "Run",
                ActionKind::RunScript(run_for(script, argument)),
            )];
            // The argument can be anything; do not keep it in the history.
            item.track_usage = false;
            item.sensitive = true;
            results.push(item);
            break;
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gh() -> Script {
        Script {
            title: "Search GitHub".into(),
            command: vec![
                "xdg-open".into(),
                "https://github.com/search?q={query}".into(),
            ],
            aliases: vec!["gh".into()],
            ..Script::default()
        }
    }

    fn uptime() -> Script {
        Script {
            title: "Uptime".into(),
            command: vec!["uptime".into(), "-p".into()],
            cwd: Some("/tmp".into()),
            output: ScriptOutput::Notify,
            confirm: true,
            ..Script::default()
        }
    }

    #[test]
    fn plain_commands_run_directly() {
        let items = items(&[uptime()]);
        let ActionKind::RunScript(run) = &items[0].actions[0].kind else {
            panic!("expected a run action");
        };
        assert_eq!(run.argv, ["uptime", "-p"]);
        assert_eq!(run.cwd, PathBuf::from("/tmp"));
        assert!(items[0].confirm.is_some());
    }

    #[test]
    fn query_commands_ask_for_the_argument() {
        let items = items(&[gh()]);
        assert!(matches!(
            &items[0].actions[0].kind,
            ActionKind::SetQuery(q) if q == "gh "
        ));
    }

    #[test]
    fn the_argument_stays_one_argument() {
        let found = query_items(&[gh(), uptime()], "GH foo; rm -rf ~ $(x)");
        assert_eq!(found.len(), 1);
        let ActionKind::RunScript(run) = &found[0].actions[0].kind else {
            panic!("expected a run action");
        };
        assert_eq!(run.argv.len(), 2);
        assert_eq!(
            run.argv[1],
            "https://github.com/search?q=foo; rm -rf ~ $(x)"
        );
        assert!(found[0].sensitive);
        assert!(query_items(&[gh()], "gh ").is_empty());
        assert!(query_items(&[gh()], "ghost").is_empty());
    }
}
