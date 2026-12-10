//! Web search: the last result of the main search opens the query in a
//! search engine. tmploc sends nothing until you push Enter.

use crate::providers::devtools::url_encode;
use crate::search::{Action, ActionKind, Category, Icon, Item};

pub const PLACEHOLDER: &str = "{query}";

/// The search engines that have a name. Other engines are a URL with
/// `{query}`.
pub const ENGINES: &[(&str, &str, &str)] = &[
    (
        "duckduckgo",
        "DuckDuckGo",
        "https://duckduckgo.com/?q={query}",
    ),
    (
        "google",
        "Google",
        "https://www.google.com/search?q={query}",
    ),
    ("bing", "Bing", "https://www.bing.com/search?q={query}"),
    (
        "brave",
        "Brave Search",
        "https://search.brave.com/search?q={query}",
    ),
    (
        "startpage",
        "Startpage",
        "https://www.startpage.com/do/search?q={query}",
    ),
    ("kagi", "Kagi", "https://kagi.com/search?q={query}"),
    (
        "ecosia",
        "Ecosia",
        "https://www.ecosia.org/search?q={query}",
    ),
];

/// The name and the URL template of an engine setting.
pub fn engine(setting: &str) -> Option<(String, String)> {
    let setting = setting.trim();
    if let Some((_, name, url)) = ENGINES
        .iter()
        .find(|(id, ..)| id.eq_ignore_ascii_case(setting))
    {
        return Some(((*name).to_owned(), (*url).to_owned()));
    }
    let valid = setting.starts_with("https://") && setting.contains(PLACEHOLDER);
    valid.then(|| {
        let host = setting
            .trim_start_matches("https://")
            .split(['/', '?'])
            .next()
            .unwrap_or(setting);
        (host.to_owned(), setting.to_owned())
    })
}

pub fn url(template: &str, query: &str) -> String {
    template.replace(PLACEHOLDER, &url_encode(query.trim()))
}

pub fn item(query: &str, setting: &str) -> Option<Item> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    let (name, template) = engine(setting)?;
    Some(Item {
        id: "web-search".into(),
        title: format!("Search {name} for \u{201c}{query}\u{201d}"),
        subtitle: "Open the search in the browser".into(),
        icon: Icon::Named("web-browser"),
        category: Category::Web,
        keywords: Vec::new(),
        actions: vec![
            Action::new("Search the Web", ActionKind::OpenUri(url(&template, query))),
            Action::new("Copy Search URL", ActionKind::Copy(url(&template, query)))
                .with_shortcut("Ctrl+C"),
        ],
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "Web",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines() {
        assert_eq!(engine("Google").unwrap().0, "Google");
        let (name, template) = engine("https://search.example.org/find?q={query}").unwrap();
        assert_eq!(name, "search.example.org");
        assert_eq!(
            url(&template, " rust & gtk "),
            "https://search.example.org/find?q=rust%20%26%20gtk"
        );
        assert!(engine("altavista").is_none());
        assert!(engine("http://example.org/?q={query}").is_none());
        assert!(engine("https://example.org/").is_none());
    }

    #[test]
    fn items() {
        assert!(item("  ", "duckduckgo").is_none());
        let item = item("hyprland lua", "duckduckgo").unwrap();
        assert!(item.title.contains("DuckDuckGo"));
        let ActionKind::OpenUri(uri) = &item.actions[0].kind else {
            panic!("expected a URL");
        };
        assert_eq!(uri, "https://duckduckgo.com/?q=hyprland%20lua");
    }
}
