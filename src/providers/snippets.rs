//! Text snippets from the settings.

use crate::config::Snippet;
use crate::search::rank::Query;
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// Fills in `{date}`, `{time}` and `{datetime}` with the local time.
pub fn expand(text: &str, now: &gtk4::glib::DateTime) -> String {
    let format = |f: &str| now.format(f).map(|s| s.to_string()).unwrap_or_default();
    text.replace("{datetime}", &format("%Y-%m-%d %H:%M"))
        .replace("{date}", &format("%Y-%m-%d"))
        .replace("{time}", &format("%H:%M"))
}

fn preview(text: &str) -> String {
    let one_line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() > 90 {
        format!("{}…", one_line.chars().take(90).collect::<String>())
    } else {
        one_line
    }
}

pub fn items(snippets: &[Snippet]) -> Vec<Item> {
    snippets
        .iter()
        .map(|snippet| Item {
            id: format!("snippet:{}", snippet.name),
            title: snippet.name.clone(),
            subtitle: preview(&snippet.text),
            icon: Icon::Named("text-x-generic"),
            category: Category::Snippet,
            keywords: snippet.aliases.clone(),
            // The text is filled in when the action runs.
            actions: vec![Action::new(
                "Copy Snippet",
                ActionKind::CopySnippet(snippet.text.clone()),
            )],
            track_usage: true,
            confirm: None,
            sensitive: false,
            section: "",
        })
        .collect()
}

/// The snippets view: all snippets, or the ones that match the query.
pub fn search(query: &str, items: &[Item]) -> Vec<Item> {
    let mut q = Query::new(query);
    let mut results: Vec<(u32, &Item)> = items
        .iter()
        .filter_map(|item| {
            if q.is_empty() {
                return Some((0, item));
            }
            q.score(&item.title, &item.keywords)
                .map(|m| ((m.tier as u32) << 24 | m.score.min(0xFF_FFFF), item))
        })
        .collect();
    if !q.is_empty() {
        results.sort_by_key(|r| std::cmp::Reverse(r.0));
    }
    results
        .into_iter()
        .map(|(_, item)| {
            let mut item = item.clone();
            item.section = "Snippets";
            item
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_filled() {
        let now = gtk4::glib::DateTime::from_local(2026, 12, 10, 9, 5, 0.0).unwrap();
        assert_eq!(
            expand("{date} {time} | {datetime}", &now),
            "2026-12-10 09:05 | 2026-12-10 09:05"
        );
        assert_eq!(expand("no placeholders", &now), "no placeholders");
    }

    #[test]
    fn view_filters_by_name_and_alias() {
        let snippets = vec![
            Snippet {
                name: "Email signature".into(),
                text: "Best regards".into(),
                aliases: vec!["sig".into()],
            },
            Snippet {
                name: "Address".into(),
                text: "Some street 1".into(),
                aliases: Vec::new(),
            },
        ];
        let items = items(&snippets);
        assert_eq!(search("", &items).len(), 2);
        assert_eq!(search("sig", &items)[0].title, "Email signature");
        assert_eq!(search("addr", &items)[0].title, "Address");
    }
}
