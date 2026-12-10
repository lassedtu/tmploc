//! Quick notes: short Markdown files in `~/.local/share/tmploc/notes/`.
//!
//! Type `note` and a text to add a note. The command "Search Notes"
//! shows the notes, the newest first. The files are ordinary text, so
//! other programs can open and change them.

use std::fs;
use std::path::{Path, PathBuf};

use crate::paths;
use crate::providers::clipboard::relative_time;
use crate::search::rank::Query;
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// The word that starts a new note in the main search.
pub const PREFIX: &str = "note ";
const MAX_NOTE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub path: PathBuf,
    pub text: String,
    /// Unix time of the last change.
    pub modified: i64,
}

impl Note {
    /// The first line, without a Markdown heading mark.
    pub fn title(&self) -> String {
        self.text
            .lines()
            .map(|l| l.trim().trim_start_matches('#').trim())
            .find(|l| !l.is_empty())
            .unwrap_or("Empty note")
            .to_owned()
    }

    fn rest(&self) -> String {
        let mut lines = self.text.lines().filter(|l| !l.trim().is_empty());
        lines.next();
        lines.collect::<Vec<_>>().join(" ")
    }
}

pub fn dir() -> PathBuf {
    paths::data_dir().join("notes")
}

/// All notes in `dir`, the newest first.
pub fn load(dir: &Path) -> Vec<Note> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut notes: Vec<Note> = entries
        .filter_map(Result::ok)
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x == "md" || x == "txt")
        })
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if !meta.is_file() || meta.len() > MAX_NOTE_BYTES {
                return None;
            }
            let modified = meta
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            Some(Note {
                path: e.path(),
                text: fs::read_to_string(e.path()).ok()?,
                modified: i64::try_from(modified).unwrap_or(0),
            })
        })
        .collect();
    notes.sort_by_key(|n| std::cmp::Reverse(n.modified));
    notes
}

/// Saves a new note. The file name is the local date and time.
pub fn add(dir: &Path, text: &str, stamp: &str) -> Result<PathBuf, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("The note is empty".into());
    }
    fs::create_dir_all(dir).map_err(|e| format!("Could not make {}: {e}", paths::display(dir)))?;
    let mut path = dir.join(format!("{stamp}.md"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stamp}-{n}.md"));
        n += 1;
    }
    fs::write(&path, format!("{text}\n")).map_err(|e| format!("Could not save the note: {e}"))?;
    Ok(path)
}

pub fn delete(path: &Path) -> Result<(), String> {
    // Delete only files in the notes folder.
    if path.parent() != Some(dir().as_path()) {
        return Err("This file is not a note".into());
    }
    fs::remove_file(path).map_err(|e| format!("Could not delete the note: {e}"))
}

/// The item that adds a note, for queries like `note buy milk`.
pub fn add_item(query: &str) -> Option<Item> {
    let lower = query.trim_start().to_lowercase();
    if !lower.starts_with(PREFIX) {
        return None;
    }
    let text = query.trim_start()[PREFIX.len()..].trim();
    if text.is_empty() {
        return None;
    }
    Some(Item {
        id: "note:add".into(),
        title: format!("Add Note: {text}"),
        subtitle: format!("Save in {}", paths::display(&dir())),
        icon: Icon::Named("note-new"),
        category: Category::Note,
        keywords: Vec::new(),
        actions: vec![Action::new(
            "Add Note",
            ActionKind::AddNote(text.to_owned()),
        )],
        track_usage: false,
        confirm: None,
        // The note text does not go into the query history.
        sensitive: true,
        section: "Notes",
    })
}

fn note_item(note: &Note, now: i64) -> Item {
    let title = note.title();
    let rest = note.rest();
    let when = relative_time(note.modified, now);
    let subtitle = if rest.is_empty() {
        when
    } else {
        format!("{when} · {}", rest.chars().take(100).collect::<String>())
    };
    Item {
        id: format!("note:{}", note.path.display()),
        title: title.clone(),
        subtitle,
        icon: Icon::Named("text-x-generic"),
        category: Category::Note,
        keywords: vec![note.text.clone()],
        actions: vec![
            Action::new(
                "Copy Note",
                ActionKind::Copy(note.text.trim_end().to_owned()),
            ),
            Action::new("Open Note", ActionKind::OpenPath(note.path.clone()))
                .with_shortcut("Ctrl+O"),
            Action::new("Delete Note", ActionKind::DeleteNote(note.path.clone()))
                .with_confirm(format!("Push Enter again to delete the note \"{title}\"")),
        ],
        track_usage: false,
        confirm: None,
        sensitive: true,
        section: "Notes",
    }
}

/// The notes view. The query matches the title or any text in the note.
pub fn search(query: &str, notes: &[Note], now: i64) -> Vec<Item> {
    let mut q = Query::new(query);
    let needle = query.trim().to_lowercase();
    let mut items: Vec<Item> = notes
        .iter()
        .filter(|n| {
            q.is_empty()
                || q.score(&n.title(), &[]).is_some()
                || n.text.to_lowercase().contains(&needle)
        })
        .map(|n| note_item(n, now))
        .collect();
    if let Some(add) = add_item(&format!("{PREFIX}{query}")).filter(|_| items.is_empty()) {
        items.push(add);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tmploc-notes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn add_load_and_search() {
        let dir = temp_dir("a");
        add(&dir, "# Shopping\nmilk\neggs", "20261210-120000").unwrap();
        let second = add(&dir, "Call Anna", "20261210-120000").unwrap();
        assert!(second.ends_with("20261210-120000-2.md"));
        assert!(add(&dir, "   ", "x").is_err());

        let notes = load(&dir);
        assert_eq!(notes.len(), 2);
        let titles: Vec<String> = notes.iter().map(Note::title).collect();
        assert!(titles.contains(&"Shopping".to_owned()));
        assert_eq!(search("eggs", &notes, 0)[0].title, "Shopping");
        assert_eq!(search("anna", &notes, 0)[0].title, "Call Anna");
        assert_eq!(search("", &notes, 0).len(), 2);
        // No match: offer to add the query as a note.
        assert_eq!(search("new idea", &notes, 0)[0].title, "Add Note: new idea");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_prefix_adds_a_note() {
        assert_eq!(
            add_item("note buy milk").unwrap().title,
            "Add Note: buy milk"
        );
        assert!(add_item("Note   x").is_some());
        assert!(add_item("note ").is_none());
        assert!(add_item("notes").is_none());
        assert!(add_item("note buy milk").unwrap().sensitive);
    }
}
