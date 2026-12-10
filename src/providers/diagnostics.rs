//! The diagnostics view: the same facts as `tmploc status`, as results.

use std::path::PathBuf;

use crate::search::rank::Query;
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// One line of the diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub label: &'static str,
    pub value: String,
    /// False if something does not operate correctly.
    pub ok: bool,
}

impl Line {
    pub fn ok(label: &'static str, value: impl Into<String>) -> Self {
        Self {
            label,
            value: value.into(),
            ok: true,
        }
    }

    pub fn problem(label: &'static str, value: impl Into<String>) -> Self {
        Self {
            label,
            value: value.into(),
            ok: false,
        }
    }
}

/// The text report, as `tmploc status` shows it.
pub fn report(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|l| {
            let label = format!("{}:", l.label);
            let mark = if l.ok { "" } else { "PROBLEM: " };
            format!("{label:<14}{mark}{}", l.value)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The programs that some features need. Missing programs are problems
/// only for the features that are on.
pub fn tools(clipboard_on: bool) -> Vec<Line> {
    let check = |name: &str, needed_for: &str, required: bool| {
        let found = crate::paths::find_program(name).is_some();
        match (found, required) {
            (true, _) => Line::ok("tool", format!("{name} (for {needed_for})")),
            (false, true) => Line::problem("tool", format!("{name} is missing (for {needed_for})")),
            (false, false) => Line::ok("tool", format!("{name} is missing (for {needed_for})")),
        }
    };
    vec![
        check("wl-copy", "copy actions", true),
        check("wl-paste", "clipboard history", clipboard_on),
        check("notify-send", "notifications", true),
        check("xdg-terminal-exec", "terminal commands", false),
    ]
}

pub fn items(query: &str, lines: &[Line], log_file: PathBuf) -> Vec<Item> {
    let report = report(lines);
    let mut items = vec![
        Item {
            id: "diagnostics:copy".into(),
            title: "Copy Diagnostics Report".into(),
            subtitle: "Copy all lines as text, for example for a bug report".into(),
            icon: Icon::Named("edit-copy"),
            category: Category::Command,
            keywords: vec!["report".into(), "copy".into()],
            actions: vec![Action::new("Copy Report", ActionKind::Copy(report))],
            track_usage: false,
            confirm: None,
            sensitive: false,
            section: "Diagnostics",
        },
        Item {
            id: "diagnostics:log".into(),
            title: "Open Log File".into(),
            subtitle: crate::paths::display(&log_file),
            icon: Icon::Named("text-x-generic"),
            category: Category::File,
            keywords: vec!["log".into()],
            actions: vec![Action::new("Open", ActionKind::OpenPath(log_file))],
            track_usage: false,
            confirm: None,
            sensitive: false,
            section: "Diagnostics",
        },
    ];
    // Problems come first.
    let mut ordered: Vec<(usize, &Line)> = lines.iter().enumerate().collect();
    ordered.sort_by_key(|(_, l)| l.ok);
    items.extend(ordered.into_iter().map(|(i, line)| Item {
        id: format!("diagnostics:{i}"),
        title: line.label.to_owned(),
        subtitle: line.value.clone(),
        icon: Icon::Named(if line.ok {
            "emblem-ok-symbolic"
        } else {
            "dialog-warning"
        }),
        category: Category::Command,
        keywords: vec![line.value.clone()],
        actions: vec![Action::new(
            "Copy Value",
            ActionKind::Copy(line.value.clone()),
        )],
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: if line.ok { "Status" } else { "Problems" },
    }));
    let mut q = Query::new(query);
    if q.is_empty() {
        return items;
    }
    items.retain(|item| q.score(&item.title, &item.keywords).is_some());
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_aligns_and_marks_problems() {
        let lines = [Line::ok("pid", "12"), Line::problem("config", "bad value")];
        assert_eq!(
            report(&lines),
            "pid:          12\nconfig:       PROBLEM: bad value"
        );
    }

    #[test]
    fn view_filters_lines() {
        let lines = [Line::ok("theme", "clean"), Line::ok("files", "3 entries")];
        let all = items("", &lines, PathBuf::from("/tmp/x.log"));
        assert_eq!(all.len(), 4);
        let found = items("theme", &lines, PathBuf::from("/tmp/x.log"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].subtitle, "clean");

        let lines = [Line::ok("a", "1"), Line::problem("b", "2")];
        let all = items("", &lines, PathBuf::from("/tmp/x.log"));
        assert_eq!((all[2].title.as_str(), all[2].section), ("b", "Problems"));
    }
}
