//! Items for the clipboard view.

use crate::search::rank::{Query, Tier};
use crate::search::{Action, ActionKind, Builtin, Category, Icon, Item};
use crate::storage::Clip;

const TITLE_CHARS: usize = 120;

/// "now", "5 min ago", "3 h ago", "2 days ago".
pub fn relative_time(then: i64, now: i64) -> String {
    let age = (now - then).max(0);
    match age {
        a if a < 60 => "now".into(),
        a if a < 3_600 => format!("{} min ago", a / 60),
        a if a < 86_400 => format!("{} h ago", a / 3_600),
        a if a < 2 * 86_400 => "yesterday".into(),
        a => format!("{} days ago", a / 86_400),
    }
}

/// The first line with text, shortened, with runs of white space as one
/// space.
pub fn title_for(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let line: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > TITLE_CHARS {
        let short: String = line.chars().take(TITLE_CHARS).collect();
        format!("{short}…")
    } else {
        line
    }
}

fn item(clip: &Clip, now: i64) -> Item {
    let lines = clip.text.lines().count().max(1);
    let chars = clip.text.chars().count();
    let mut parts = vec![relative_time(clip.copied, now)];
    if lines > 1 {
        parts.push(format!("{lines} lines"));
    }
    parts.push(format!("{chars} characters"));
    let subtitle = parts.join(" · ");
    Item {
        id: format!("clip:{}", clip.copied),
        title: title_for(&clip.text),
        subtitle,
        icon: Icon::Named("edit-paste"),
        category: Category::Clipboard,
        keywords: Vec::new(),
        actions: vec![
            Action::new("Copy", ActionKind::Copy(clip.text.clone())),
            Action::new("Delete Entry", ActionKind::DeleteClip(clip.text.clone()))
                .with_shortcut("Ctrl+Delete"),
        ],
        track_usage: false,
        confirm: None,
        sensitive: true,
        section: "",
    }
}

/// The items for the clipboard view. Newest first; a query keeps the
/// entries that contain it or match its words in order.
pub fn search(query: &str, clips: &[Clip], enabled: bool, now: i64) -> Vec<Item> {
    if !enabled {
        return vec![Item {
            id: "clip:off".into(),
            title: "Clipboard history is off".into(),
            subtitle: "Set enabled = true in the [clipboard] section of the settings".into(),
            icon: Icon::Named("dialog-information"),
            category: Category::Clipboard,
            keywords: Vec::new(),
            actions: vec![Action::new(
                "Open tmploc Settings",
                ActionKind::Builtin(Builtin::OpenSettings),
            )],
            track_usage: false,
            confirm: None,
            sensitive: false,
            section: "",
        }];
    }
    let mut q = Query::new(query);
    clips
        .iter()
        .filter(|clip| {
            q.is_empty()
                || q.score(&clip.text, &[])
                    .is_some_and(|m| m.tier >= Tier::WordStart)
                || clip
                    .text
                    .to_lowercase()
                    .contains(&query.trim().to_lowercase())
        })
        .map(|clip| {
            let mut item = item(clip, now);
            item.section = "Clipboard History";
            item
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_times() {
        assert_eq!(title_for("\n\n  hello   world  \nsecond"), "hello world");
        assert_eq!(title_for(&"x".repeat(200)).chars().count(), TITLE_CHARS + 1);
        assert_eq!(relative_time(100, 110), "now");
        assert_eq!(relative_time(0, 300), "5 min ago");
        assert_eq!(relative_time(0, 3 * 86_400), "3 days ago");
    }

    #[test]
    fn search_filters_and_disabled_state() {
        let clips = vec![
            Clip {
                text: "git push origin main".into(),
                copied: 2,
            },
            Clip {
                text: "hello there".into(),
                copied: 1,
            },
        ];
        assert_eq!(search("", &clips, true, 10).len(), 2);
        let hits = search("push", &clips, true, 10);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].sensitive);
        let off = search("", &clips, false, 10);
        assert_eq!(off.len(), 1);
        assert_eq!(off[0].id, "clip:off");
    }
}
