//! Quicklinks: named shortcuts to URLs and local paths.

use crate::config::Quicklink;
use crate::paths;
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// A target with a scheme (`https://`, `mailto:`) is a URI. Anything else
/// is a local path.
pub fn is_uri(target: &str) -> bool {
    let Some((scheme, _)) = target.split_once(':') else {
        return false;
    };
    !scheme.is_empty()
        && scheme.len() > 1 // not a Windows drive letter
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

pub fn items(links: &[Quicklink]) -> Vec<Item> {
    links
        .iter()
        .map(|link| {
            let target = link.target.trim();
            let (subtitle, icon, actions) = if is_uri(target) {
                (
                    target.to_owned(),
                    Icon::Named("applications-internet"),
                    vec![
                        Action::new("Open", ActionKind::OpenUri(target.to_owned())),
                        Action::new("Copy Link", ActionKind::Copy(target.to_owned()))
                            .with_shortcut("Ctrl+C"),
                    ],
                )
            } else {
                let path = paths::expand_tilde(target);
                let icon = if path.is_dir() || (!path.exists() && path.extension().is_none()) {
                    "folder"
                } else {
                    "text-x-generic"
                };
                (
                    paths::display(&path),
                    Icon::Named(icon),
                    vec![
                        Action::new("Open", ActionKind::OpenPath(path.clone())),
                        Action::new("Show in Folder", ActionKind::RevealPath(path.clone())),
                        Action::new("Copy Path", ActionKind::Copy(path.display().to_string()))
                            .with_shortcut("Ctrl+C"),
                    ],
                )
            };
            Item {
                id: format!("link:{}", link.title),
                title: link.title.clone(),
                subtitle,
                icon,
                category: Category::Quicklink,
                keywords: link.aliases.clone(),
                actions,
                track_usage: true,
                confirm: None,
                sensitive: false,
                section: "",
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_detection() {
        assert!(is_uri("https://example.com"));
        assert!(is_uri("mailto:me@example.com"));
        assert!(!is_uri("~/Documents"));
        assert!(!is_uri("/etc/hosts"));
        assert!(!is_uri("C:/Windows"));
        assert!(!is_uri("notes"));
    }
}
