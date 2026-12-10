//! Fuzzy matching and ranking.
//!
//! Ranking is deterministic. The order is:
//! 1. Match tier: exact title or alias, then prefix, then word start,
//!    then a plain fuzzy match.
//! 2. Fuzzy score plus a bounded bonus for recent and frequent use.
//! 3. Category, then title.
//!
//! The history bonus only reorders items in the same tier, so usage never
//! pushes a weak match above an exact or prefix match.

use std::cmp::Ordering;
use std::collections::HashMap;

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::storage::Usage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Fuzzy = 0,
    WordStart = 1,
    Prefix = 2,
    Exact = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchScore {
    pub tier: Tier,
    pub score: u32,
}

/// A query, prepared once and used for many candidates.
pub struct Query {
    lower: String,
    pattern: Pattern,
    matcher: Matcher,
    buf: Vec<char>,
}

impl Query {
    pub fn new(text: &str) -> Self {
        let text = text.trim();
        Self {
            lower: text.to_lowercase(),
            pattern: Pattern::new(
                text,
                CaseMatching::Ignore,
                Normalization::Smart,
                AtomKind::Fuzzy,
            ),
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lower.is_empty()
    }

    /// The character positions in `haystack` to highlight: the first
    /// place where the query appears as one run. Scattered fuzzy matches
    /// are not highlighted, because they look like noise.
    pub fn indices(&self, haystack: &str) -> Vec<usize> {
        if self.is_empty() {
            return Vec::new();
        }
        let hay: Vec<char> = haystack.chars().flat_map(char::to_lowercase).collect();
        let needle: Vec<char> = self.lower.chars().collect();
        // Lowercasing can change the number of characters (rare); then the
        // positions do not line up, so do not highlight.
        if hay.len() != haystack.chars().count() {
            return Vec::new();
        }
        hay.windows(needle.len())
            .position(|window| window == needle.as_slice())
            .map(|start| (start..start + needle.len()).collect())
            .unwrap_or_default()
    }

    fn fuzzy(&mut self, haystack: &str) -> Option<u32> {
        let hay = Utf32Str::new(haystack, &mut self.buf);
        self.pattern.score(hay, &mut self.matcher)
    }

    /// Matches a title plus extra keywords. Keywords score a little less
    /// than the title.
    pub fn score(&mut self, title: &str, keywords: &[String]) -> Option<MatchScore> {
        if self.is_empty() {
            return None;
        }
        let title_lower = title.to_lowercase();
        let mut best: Option<MatchScore> = self.fuzzy(title).map(|score| MatchScore {
            tier: tier(&self.lower, &title_lower),
            score,
        });

        for keyword in keywords {
            let Some(score) = self.fuzzy(keyword) else {
                continue;
            };
            let candidate = MatchScore {
                tier: tier(&self.lower, &keyword.to_lowercase()),
                score: score * 3 / 4,
            };
            if best.is_none_or(|b| better(candidate, b)) {
                best = Some(candidate);
            }
        }
        best
    }
}

fn better(a: MatchScore, b: MatchScore) -> bool {
    (a.tier, a.score) > (b.tier, b.score)
}

fn tier(query: &str, candidate: &str) -> Tier {
    if candidate == query {
        Tier::Exact
    } else if candidate.starts_with(query) {
        Tier::Prefix
    } else if candidate
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| !word.is_empty() && word.starts_with(query))
    {
        Tier::WordStart
    } else {
        Tier::Fuzzy
    }
}

/// The history bonus, in fuzzy-score units. `now` and `last_used` are
/// Unix seconds.
pub fn history_bonus(usage: Option<&Usage>, now: i64) -> u32 {
    let Some(usage) = usage else { return 0 };
    let frequency = (usage.count.min(25) as u32) * 4;
    let age = now.saturating_sub(usage.last_used);
    let recency = match age {
        a if a < 3_600 => 40,
        a if a < 86_400 => 25,
        a if a < 7 * 86_400 => 12,
        a if a < 30 * 86_400 => 4,
        _ => 0,
    };
    frequency + recency
}

/// A sortable entry. Lower `Ord` means earlier in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankKey {
    pub tier: Tier,
    pub total: u32,
    pub category: crate::search::Category,
    pub title: String,
}

impl Ord for RankKey {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .tier
            .cmp(&self.tier)
            .then(other.total.cmp(&self.total))
            .then(self.category.cmp(&other.category))
            .then_with(|| self.title.to_lowercase().cmp(&other.title.to_lowercase()))
    }
}

impl PartialOrd for RankKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn rank_key(
    m: MatchScore,
    category: crate::search::Category,
    title: &str,
    usage: Option<&Usage>,
    now: i64,
) -> RankKey {
    RankKey {
        tier: m.tier,
        total: m.score + history_bonus(usage, now),
        category,
        title: title.to_owned(),
    }
}

/// Sorts recent items for the empty-query view: most recent first.
pub fn recent_order(history: &HashMap<String, Usage>) -> Vec<String> {
    let mut entries: Vec<_> = history.iter().collect();
    entries.sort_by(|a, b| b.1.last_used.cmp(&a.1.last_used).then(a.0.cmp(b.0)));
    entries.into_iter().map(|(id, _)| id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::Category;

    fn score(query: &str, title: &str) -> Option<MatchScore> {
        Query::new(query).score(title, &[])
    }

    #[test]
    fn tiers_are_assigned() {
        assert_eq!(score("firefox", "Firefox").unwrap().tier, Tier::Exact);
        assert_eq!(score("fire", "Firefox").unwrap().tier, Tier::Prefix);
        assert_eq!(
            score("code", "Visual Studio Code").unwrap().tier,
            Tier::WordStart
        );
        assert_eq!(score("ffx", "Firefox").unwrap().tier, Tier::Fuzzy);
        assert!(score("zzz", "Firefox").is_none());
    }

    #[test]
    fn indices_mark_the_matched_characters() {
        assert_eq!(Query::new("fox").indices("Firefox"), vec![4, 5, 6]);
        assert_eq!(Query::new("ffx").indices("Firefox"), Vec::<usize>::new());
        assert_eq!(Query::new("zzz").indices("Firefox"), Vec::<usize>::new());
        assert_eq!(Query::new("").indices("Firefox"), Vec::<usize>::new());
    }

    #[test]
    fn empty_query_matches_nothing() {
        assert!(score("", "Firefox").is_none());
        assert!(score("   ", "Firefox").is_none());
    }

    #[test]
    fn keywords_match_with_lower_weight() {
        let mut q = Query::new("browser");
        let by_keyword = q.score("Firefox", &["browser".into()]).unwrap();
        assert_eq!(by_keyword.tier, Tier::Exact);
        let by_title = q.score("Browser", &[]).unwrap();
        assert!(by_title.score > by_keyword.score);
    }

    #[test]
    fn history_does_not_beat_a_better_tier() {
        let now = 1_000_000;
        let heavy = Usage {
            count: 1_000,
            last_used: now,
        };
        let exact = rank_key(
            score("term", "Term").unwrap(),
            Category::Application,
            "Term",
            None,
            now,
        );
        let fuzzy = rank_key(
            score("term", "The Remote Manager").unwrap(),
            Category::Application,
            "The Remote Manager",
            Some(&heavy),
            now,
        );
        assert!(exact < fuzzy);
    }

    #[test]
    fn history_reorders_inside_a_tier() {
        let now = 1_000_000;
        let used = Usage {
            count: 10,
            last_used: now - 60,
        };
        let a = rank_key(
            score("fi", "Files").unwrap(),
            Category::Application,
            "Files",
            None,
            now,
        );
        let b = rank_key(
            score("fi", "Firefox").unwrap(),
            Category::Application,
            "Firefox",
            Some(&used),
            now,
        );
        assert!(b < a);
    }

    #[test]
    fn bonus_is_bounded() {
        let now = 10_000_000;
        let max = Usage {
            count: i64::MAX,
            last_used: now,
        };
        assert_eq!(history_bonus(Some(&max), now), 140);
        assert_eq!(history_bonus(None, now), 0);
        let old = Usage {
            count: 1,
            last_used: 0,
        };
        assert_eq!(history_bonus(Some(&old), now), 4);
    }

    #[test]
    fn ties_break_by_category_then_title() {
        let m = MatchScore {
            tier: Tier::Prefix,
            score: 50,
        };
        let mut keys = [
            rank_key(m, Category::File, "b", None, 0),
            rank_key(m, Category::Application, "b", None, 0),
            rank_key(m, Category::Application, "a", None, 0),
        ];
        keys.sort();
        let order: Vec<_> = keys
            .iter()
            .map(|k| (k.category, k.title.as_str()))
            .collect();
        assert_eq!(
            order,
            [
                (Category::Application, "a"),
                (Category::Application, "b"),
                (Category::File, "b")
            ]
        );
    }

    #[test]
    fn recent_order_is_newest_first() {
        let mut h = HashMap::new();
        h.insert(
            "a".to_owned(),
            Usage {
                count: 9,
                last_used: 10,
            },
        );
        h.insert(
            "b".to_owned(),
            Usage {
                count: 1,
                last_used: 30,
            },
        );
        h.insert(
            "c".to_owned(),
            Usage {
                count: 1,
                last_used: 20,
            },
        );
        assert_eq!(recent_order(&h), ["b", "c", "a"]);
    }
}
