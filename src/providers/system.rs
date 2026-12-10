//! System commands: lock, log out, suspend, reboot and shut down.
//!
//! On Omarchy, tmploc uses the Omarchy scripts, because they close the
//! applications correctly first. On other systems it uses systemd. A
//! command shows only if one of its programs is installed.

use crate::config::ScriptOutput;
use crate::paths;
use crate::providers::scripts::Run;
use crate::search::{Action, ActionKind, Category, Icon, Item};

struct Spec {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static [&'static str],
    icon: &'static str,
    /// The first command whose program is installed is used.
    candidates: &'static [&'static [&'static str]],
    confirm: Option<&'static str>,
}

const SPECS: &[Spec] = &[
    Spec {
        id: "lock",
        title: "Lock Screen",
        subtitle: "Lock the session",
        keywords: &["lock", "screen", "away"],
        icon: "system-lock-screen",
        candidates: &[&["omarchy-system-lock"], &["loginctl", "lock-session"]],
        confirm: None,
    },
    Spec {
        id: "suspend",
        title: "Suspend",
        subtitle: "Put the computer to sleep",
        keywords: &["sleep", "suspend"],
        icon: "system-suspend",
        candidates: &[&["systemctl", "suspend"]],
        confirm: None,
    },
    Spec {
        id: "logout",
        title: "Log Out",
        subtitle: "Close all applications and end the session",
        keywords: &["logout", "sign out", "exit", "session"],
        icon: "system-log-out",
        candidates: &[
            &["omarchy-system", "logout"],
            &["uwsm", "stop"],
            &["loginctl", "terminate-session", "self"],
        ],
        confirm: Some("Push Enter again to log out. Unsaved work can be lost"),
    },
    Spec {
        id: "reboot",
        title: "Reboot",
        subtitle: "Close all applications and restart the computer",
        keywords: &["restart", "reboot"],
        icon: "system-reboot",
        candidates: &[&["omarchy-system", "reboot"], &["systemctl", "reboot"]],
        confirm: Some("Push Enter again to reboot. Unsaved work can be lost"),
    },
    Spec {
        id: "shutdown",
        title: "Shut Down",
        subtitle: "Close all applications and turn off the computer",
        keywords: &["shutdown", "power off", "poweroff", "turn off"],
        icon: "system-shutdown",
        candidates: &[&["omarchy-system", "shutdown"], &["systemctl", "poweroff"]],
        confirm: Some("Push Enter again to shut down. Unsaved work can be lost"),
    },
];

fn item(spec: &Spec, argv: &[&str]) -> Item {
    let run = Run {
        title: spec.title.into(),
        argv: argv.iter().map(|a| (*a).to_owned()).collect(),
        cwd: paths::expand_tilde("~"),
        terminal: false,
        output: ScriptOutput::None,
    };
    Item {
        id: format!("system:{}", spec.id),
        title: spec.title.into(),
        subtitle: spec.subtitle.into(),
        icon: Icon::Named(spec.icon),
        category: Category::System,
        keywords: spec.keywords.iter().map(|k| (*k).to_owned()).collect(),
        actions: vec![Action::new(spec.title, ActionKind::RunScript(run))],
        // Keep commands that end the session out of the recent list.
        track_usage: spec.confirm.is_none(),
        confirm: spec.confirm.map(String::from),
        sensitive: false,
        section: "",
    }
}

/// The system commands that this computer can run.
pub fn items() -> Vec<Item> {
    items_with(|program| paths::find_program(program).is_some())
}

fn items_with(installed: impl Fn(&str) -> bool) -> Vec<Item> {
    SPECS
        .iter()
        .filter_map(|spec| {
            let argv = spec.candidates.iter().find(|c| installed(c[0]))?;
            Some(item(spec, argv))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(item: &Item) -> Vec<String> {
        match &item.actions[0].kind {
            ActionKind::RunScript(run) => run.argv.clone(),
            _ => panic!("expected a run action"),
        }
    }

    #[test]
    fn omarchy_scripts_come_first() {
        let items = items_with(|_| true);
        let reboot = items.iter().find(|i| i.id == "system:reboot").unwrap();
        assert_eq!(argv(reboot), ["omarchy-system", "reboot"]);
        assert!(reboot.confirm.is_some());
    }

    #[test]
    fn falls_back_and_hides_missing_commands() {
        let items = items_with(|p| p == "systemctl");
        let ids: Vec<_> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["system:suspend", "system:reboot", "system:shutdown"]);
        assert_eq!(argv(&items[1]), ["systemctl", "reboot"]);
    }

    #[test]
    fn destructive_commands_ask_first() {
        for item in items_with(|_| true) {
            let destructive =
                ["system:logout", "system:reboot", "system:shutdown"].contains(&item.id.as_str());
            assert_eq!(item.confirm.is_some(), destructive, "{}", item.id);
        }
    }
}
