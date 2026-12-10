//! The emoji picker: search emoji by name or shortcode, copy the result.

use crate::search::rank::{self, Query};
use crate::search::{Action, ActionKind, Category, Icon, Item};
use crate::storage::{self, UserData};

const RECENT: usize = 16;
const ID_PREFIX: &str = "emoji:";

fn group_name(group: emojis::Group) -> &'static str {
    use emojis::Group;
    match group {
        Group::SmileysAndEmotion => "Smileys & Emotion",
        Group::PeopleAndBody => "People & Body",
        Group::AnimalsAndNature => "Animals & Nature",
        Group::FoodAndDrink => "Food & Drink",
        Group::TravelAndPlaces => "Travel & Places",
        Group::Activities => "Activities",
        Group::Objects => "Objects",
        Group::Symbols => "Symbols",
        Group::Flags => "Flags",
    }
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn item(emoji: &'static emojis::Emoji, section: &'static str) -> Item {
    let glyph = emoji.as_str().to_owned();
    let shortcodes: Vec<String> = emoji.shortcodes().map(|s| format!(":{s}:")).collect();
    Item {
        id: format!("{ID_PREFIX}{glyph}"),
        title: capitalize(emoji.name()),
        subtitle: shortcodes.join("  "),
        icon: Icon::Text(glyph.clone()),
        category: Category::Emoji,
        keywords: emoji.shortcodes().map(str::to_owned).collect(),
        actions: vec![
            Action::new("Copy Emoji", ActionKind::Copy(glyph)),
            Action::new("Copy Name", ActionKind::Copy(emoji.name().to_owned())),
        ],
        track_usage: true,
        confirm: None,
        sensitive: false,
        section,
    }
}

/// The emoji results for a query. An empty query shows recent emoji, then
/// all emoji by group.
pub fn search(query: &str, user: &UserData, limit: usize) -> Vec<Item> {
    let mut results = Vec::new();
    if query.trim().is_empty() {
        for id in rank::recent_order(&user.usage) {
            if results.len() >= RECENT {
                break;
            }
            if let Some(emoji) = id.strip_prefix(ID_PREFIX).and_then(emojis::get) {
                results.push(item(emoji, "Recent"));
            }
        }
        let recent: std::collections::HashSet<String> =
            results.iter().map(|i| i.id.clone()).collect();
        for emoji in emojis::iter() {
            if results.len() >= limit {
                break;
            }
            let candidate = item(emoji, group_name(emoji.group()));
            if !recent.contains(&candidate.id) {
                results.push(candidate);
            }
        }
        return results;
    }

    let mut q = Query::new(query.trim().trim_matches(':'));
    let now = storage::now();
    let mut scored: Vec<(rank::RankKey, &'static emojis::Emoji)> = emojis::iter()
        .filter_map(|emoji| {
            let keywords: Vec<String> = emoji.shortcodes().map(str::to_owned).collect();
            let m = q.score(emoji.name(), &keywords)?;
            let usage = user.usage.get(&format!("{ID_PREFIX}{}", emoji.as_str()));
            Some((
                rank::rank_key(m, Category::Emoji, emoji.name(), usage, now),
                emoji,
            ))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, emoji)| item(emoji, "Emoji"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_name_and_shortcode() {
        let user = UserData::default();
        let by_name = search("thumbs up", &user, 10);
        assert_eq!(by_name[0].icon_text(), Some("👍"));
        let by_code = search(":tada:", &user, 10);
        assert_eq!(by_code[0].icon_text(), Some("🎉"));
    }

    #[test]
    fn empty_query_lists_recent_first() {
        let mut user = UserData::default();
        user.usage.insert(
            "emoji:🔥".into(),
            storage::Usage {
                count: 1,
                last_used: 5,
            },
        );
        let results = search("", &user, 50);
        assert_eq!(results[0].icon_text(), Some("🔥"));
        assert_eq!(results[0].section, "Recent");
        assert_eq!(results.len(), 50);
        assert_eq!(
            results
                .iter()
                .filter(|i| i.icon_text() == Some("🔥"))
                .count(),
            1
        );
    }
}
