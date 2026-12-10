//! File and directory search over an index of names.
//!
//! The index and the search both run on worker threads. Only plain data
//! (paths and scores) crosses back to the GTK thread.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::config::FilesConfig;
use crate::search::rank::{MatchScore, Query, Tier};

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
}

#[derive(Debug, Default)]
pub struct Index {
    pub entries: Vec<Entry>,
    pub truncated: bool,
}

/// Walks the configured roots. Symbolic links are not followed, so a link
/// loop cannot make the walk run forever. Unreadable directories are
/// skipped.
pub fn build_index(config: &FilesConfig) -> Index {
    let started = Instant::now();
    let mut index = Index::default();
    let mut skipped = 0usize;
    let mut stack: Vec<(PathBuf, usize)> = config
        .root_paths()
        .into_iter()
        .filter(|p| p.is_dir())
        .map(|p| (p, 0))
        .collect();

    'walk: while let Some((dir, depth)) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            skipped += 1;
            continue;
        };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !config.include_hidden && name.starts_with('.') {
                continue;
            }
            if config.exclude.contains(&name) {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let is_dir = file_type.is_dir();
            let path = entry.path();
            if is_dir && depth + 1 < config.max_depth {
                stack.push((path.clone(), depth + 1));
            }
            index.entries.push(Entry { path, name, is_dir });
            if index.entries.len() >= config.max_entries {
                index.truncated = true;
                break 'walk;
            }
        }
    }
    tracing::info!(
        "file index: {} entries in {:.0?}{}{}",
        index.entries.len(),
        started.elapsed(),
        if index.truncated {
            " (limit reached)"
        } else {
            ""
        },
        if skipped > 0 {
            format!(", {skipped} directories not readable")
        } else {
            String::new()
        }
    );
    index
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub path: PathBuf,
    pub is_dir: bool,
    pub score: MatchScore,
}

/// Finds the best `limit` entries for `query`. A query with `/` also
/// matches against the full path.
pub fn search(index: &Index, query: &str, limit: usize) -> Vec<Hit> {
    let mut q = Query::new(query);
    if q.is_empty() {
        return Vec::new();
    }
    let match_path = query.contains('/');
    let needle = query.trim().to_lowercase();
    let mut hits: Vec<Hit> = Vec::new();
    for entry in &index.entries {
        let score = if match_path {
            let path = crate::paths::display(&entry.path);
            q.score(&path, &[])
        } else {
            // A file name match must be close: the query appears in the
            // name, or it matches the start of a word. A loose fuzzy match
            // over many files gives too much noise.
            q.score(&entry.name, &[]).filter(|s| {
                s.tier >= Tier::WordStart || entry.name.to_lowercase().contains(&needle)
            })
        };
        if let Some(score) = score {
            hits.push(Hit {
                path: entry.path.clone(),
                is_dir: entry.is_dir,
                score,
            });
        }
    }
    hits.sort_by(|a, b| {
        (b.score.tier, b.score.score)
            .cmp(&(a.score.tier, a.score.score))
            .then(depth(&a.path).cmp(&depth(&b.path)))
            .then(a.path.cmp(&b.path))
    });
    hits.truncate(limit);
    hits
}

fn depth(path: &Path) -> usize {
    path.components().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_tree() -> PathBuf {
        let root = std::env::temp_dir().join(format!("tmploc-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["docs/reports", "node_modules/pkg", ".hidden", "a/b/c/d"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in [
            "docs/reports/annual-report.pdf",
            "docs/notes.md",
            "node_modules/pkg/report.js",
            ".hidden/report.txt",
            "a/b/c/d/deep-report.txt",
        ] {
            std::fs::write(root.join(file), b"").unwrap();
        }
        root
    }

    #[test]
    fn index_respects_exclusions_hidden_and_depth() {
        let root = temp_tree();
        let config = FilesConfig {
            roots: vec![root.display().to_string()],
            max_depth: 3,
            ..FilesConfig::default()
        };
        let index = build_index(&config);
        let names: Vec<_> = index.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"annual-report.pdf"));
        assert!(names.contains(&"notes.md"));
        assert!(!names.contains(&"report.js"), "node_modules is excluded");
        assert!(!names.contains(&"report.txt"), "hidden is skipped");
        assert!(!names.contains(&"deep-report.txt"), "too deep");
        assert!(!index.truncated);

        assert!(
            search(&index, "nts", 10).is_empty(),
            "loose fuzzy matches are dropped"
        );

        let hits = search(&index, "notes", 10);
        assert_eq!(hits[0].path, root.join("docs/notes.md"));
        assert_eq!(hits[0].score.tier, Tier::Prefix);

        let hits = search(&index, "docs/rep", 10);
        assert_eq!(hits[0].path, root.join("docs/reports"));

        let limited = build_index(&FilesConfig {
            max_entries: 2,
            ..config
        });
        assert_eq!(limited.entries.len(), 2);
        assert!(limited.truncated);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_roots_give_an_empty_index() {
        let config = FilesConfig {
            roots: vec!["/nonexistent/tmploc".into()],
            ..FilesConfig::default()
        };
        assert!(build_index(&config).entries.is_empty());
    }
}
