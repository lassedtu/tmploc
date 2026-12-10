//! Persistent data in SQLite: the usage history.
//!
//! The schema version is in `PRAGMA user_version`. Each migration moves the
//! database up one version.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub count: i64,
    /// Unix seconds.
    pub last_used: i64,
}

/// The personal data that ranking and the empty view use.
#[derive(Clone, Debug, Default)]
pub struct UserData {
    pub usage: HashMap<String, Usage>,
    /// Favorite item ids, in display order.
    pub favorites: Vec<String>,
}

impl UserData {
    pub fn is_favorite(&self, id: &str) -> bool {
        self.favorites.iter().any(|f| f == id)
    }
}

/// The longest query that the query history keeps.
pub const MAX_QUERY_LEN: usize = 100;
/// The number of queries that the query history keeps.
pub const MAX_QUERIES: usize = 100;

const MIGRATIONS: &[&str] = &[
    // 1: usage history.
    "CREATE TABLE usage (
        id        TEXT PRIMARY KEY NOT NULL,
        count     INTEGER NOT NULL DEFAULT 0,
        last_used INTEGER NOT NULL
    ) STRICT;",
    // 2: favorites and the query history.
    "CREATE TABLE favorites (
        id       TEXT PRIMARY KEY NOT NULL,
        position INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE queries (
        query     TEXT PRIMARY KEY NOT NULL,
        last_used INTEGER NOT NULL
    ) STRICT;",
    // 3: clipboard history.
    "CREATE TABLE clipboard (
        text   TEXT PRIMARY KEY NOT NULL,
        copied INTEGER NOT NULL
    ) STRICT;",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    /// Unix seconds.
    pub copied: i64,
}

pub struct Storage {
    conn: Connection,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Storage {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(2))?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let version = usize::try_from(version).unwrap_or(0);
        if version > MIGRATIONS.len() {
            tracing::warn!(
                "database schema {version} is newer than this tmploc ({}); continuing",
                MIGRATIONS.len()
            );
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(
                None,
                "user_version",
                i64::try_from(i + 1).unwrap_or(i64::MAX),
            )?;
            tx.commit()?;
            tracing::info!("database migrated to schema {}", i + 1);
        }
        Ok(Self { conn })
    }

    pub fn record_use(&self, id: &str, at: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO usage (id, count, last_used) VALUES (?1, 1, ?2)
             ON CONFLICT(id) DO UPDATE SET count = count + 1, last_used = ?2",
            params![id, at],
        )?;
        Ok(())
    }

    pub fn forget(&self, id: &str) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM usage WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear(&self) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM usage", [])?;
        Ok(())
    }

    pub fn user_data(&self) -> rusqlite::Result<UserData> {
        Ok(UserData {
            usage: self.all()?,
            favorites: self.favorites()?,
        })
    }

    pub fn favorites(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM favorites ORDER BY position, id")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect()
    }

    pub fn add_favorite(&self, id: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO favorites (id, position)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM favorites))",
            params![id],
        )?;
        Ok(())
    }

    pub fn remove_favorite(&self, id: &str) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM favorites WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Moves a favorite one place up (`-1`) or down (`1`).
    pub fn move_favorite(&self, id: &str, delta: i64) -> rusqlite::Result<()> {
        let mut ids = self.favorites()?;
        let Some(from) = ids.iter().position(|f| f == id) else {
            return Ok(());
        };
        let to = (from as i64 + delta).clamp(0, ids.len() as i64 - 1) as usize;
        let moved = ids.remove(from);
        ids.insert(to, moved);
        let tx = self.conn.unchecked_transaction()?;
        for (position, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE favorites SET position = ?1 WHERE id = ?2",
                params![position as i64, id],
            )?;
        }
        tx.commit()
    }

    /// Saves a query in the query history. Long queries are not saved.
    pub fn record_query(&self, query: &str, at: i64) -> rusqlite::Result<()> {
        let query = query.trim();
        if query.is_empty() || query.chars().count() > MAX_QUERY_LEN {
            return Ok(());
        }
        self.conn.execute(
            "INSERT INTO queries (query, last_used) VALUES (?1, ?2)
             ON CONFLICT(query) DO UPDATE SET last_used = ?2",
            params![query, at],
        )?;
        self.conn.execute(
            "DELETE FROM queries WHERE query NOT IN
             (SELECT query FROM queries ORDER BY last_used DESC LIMIT ?1)",
            params![MAX_QUERIES as i64],
        )?;
        Ok(())
    }

    /// The query history, newest first.
    pub fn queries(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT query FROM queries ORDER BY last_used DESC, query")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect()
    }

    pub fn clear_queries(&self) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM queries", [])?;
        Ok(())
    }

    pub fn store_clip(&self, text: &str, at: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO clipboard (text, copied) VALUES (?1, ?2)
             ON CONFLICT(text) DO UPDATE SET copied = ?2",
            params![text, at],
        )?;
        Ok(())
    }

    /// Deletes entries past the count limit or older than the retention.
    pub fn prune_clips(
        &self,
        max_items: usize,
        retention_days: u32,
        now: i64,
    ) -> rusqlite::Result<()> {
        let oldest = now - i64::from(retention_days) * 86_400;
        self.conn
            .execute("DELETE FROM clipboard WHERE copied < ?1", params![oldest])?;
        self.conn.execute(
            "DELETE FROM clipboard WHERE text NOT IN
             (SELECT text FROM clipboard ORDER BY copied DESC LIMIT ?1)",
            params![max_items as i64],
        )?;
        Ok(())
    }

    /// The clipboard history, newest first.
    pub fn clips(&self) -> rusqlite::Result<Vec<Clip>> {
        let mut stmt = self
            .conn
            .prepare("SELECT text, copied FROM clipboard ORDER BY copied DESC")?;
        let rows = stmt.query_map([], |r| {
            Ok(Clip {
                text: r.get(0)?,
                copied: r.get(1)?,
            })
        })?;
        rows.collect()
    }

    pub fn delete_clip(&self, text: &str) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM clipboard WHERE text = ?1", params![text])?;
        Ok(())
    }

    pub fn clear_clips(&self) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM clipboard", [])?;
        Ok(())
    }

    pub fn all(&self) -> rusqlite::Result<HashMap<String, Usage>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, count, last_used FROM usage")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Usage {
                    count: r.get(1)?,
                    last_used: r.get(2)?,
                },
            ))
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_counts_and_times() {
        let s = Storage::open_in_memory().unwrap();
        s.record_use("app:a", 10).unwrap();
        s.record_use("app:a", 20).unwrap();
        s.record_use("app:b", 15).unwrap();
        let all = s.all().unwrap();
        assert_eq!(
            all["app:a"],
            Usage {
                count: 2,
                last_used: 20
            }
        );
        assert_eq!(
            all["app:b"],
            Usage {
                count: 1,
                last_used: 15
            }
        );
    }

    #[test]
    fn forget_and_clear() {
        let s = Storage::open_in_memory().unwrap();
        s.record_use("a", 1).unwrap();
        s.record_use("b", 1).unwrap();
        s.forget("a").unwrap();
        assert_eq!(s.all().unwrap().len(), 1);
        s.clear().unwrap();
        assert!(s.all().unwrap().is_empty());
    }

    #[test]
    fn favorites_keep_their_order() {
        let s = Storage::open_in_memory().unwrap();
        s.add_favorite("a").unwrap();
        s.add_favorite("b").unwrap();
        s.add_favorite("c").unwrap();
        s.add_favorite("a").unwrap();
        assert_eq!(s.favorites().unwrap(), ["a", "b", "c"]);
        s.move_favorite("c", -1).unwrap();
        assert_eq!(s.favorites().unwrap(), ["a", "c", "b"]);
        s.move_favorite("a", -1).unwrap();
        assert_eq!(s.favorites().unwrap(), ["a", "c", "b"]);
        s.remove_favorite("c").unwrap();
        assert_eq!(s.favorites().unwrap(), ["a", "b"]);
        assert!(s.user_data().unwrap().is_favorite("b"));
    }

    #[test]
    fn query_history_is_newest_first_and_bounded() {
        let s = Storage::open_in_memory().unwrap();
        s.record_query("fire", 1).unwrap();
        s.record_query("term", 2).unwrap();
        s.record_query("fire", 3).unwrap();
        s.record_query("   ", 4).unwrap();
        s.record_query(&"x".repeat(MAX_QUERY_LEN + 1), 5).unwrap();
        assert_eq!(s.queries().unwrap(), ["fire", "term"]);
        for i in 0..(MAX_QUERIES + 10) {
            s.record_query(&format!("q{i}"), 10 + i as i64).unwrap();
        }
        assert_eq!(s.queries().unwrap().len(), MAX_QUERIES);
        s.clear_queries().unwrap();
        assert_eq!(s.queries().unwrap(), Vec::<String>::new());
    }

    #[test]
    fn clipboard_history_is_pruned() {
        let s = Storage::open_in_memory().unwrap();
        let day = 86_400;
        s.store_clip("old", 0).unwrap();
        s.store_clip("a", 10 * day).unwrap();
        s.store_clip("b", 10 * day + 1).unwrap();
        s.store_clip("c", 10 * day + 2).unwrap();
        s.store_clip("a", 10 * day + 3).unwrap();
        s.prune_clips(2, 7, 10 * day + 4).unwrap();
        let texts: Vec<_> = s.clips().unwrap().into_iter().map(|c| c.text).collect();
        assert_eq!(texts, ["a", "c"]);
        s.delete_clip("a").unwrap();
        assert_eq!(s.clips().unwrap().len(), 1);
        s.clear_clips().unwrap();
        assert_eq!(s.clips().unwrap(), Vec::new());
    }

    #[test]
    fn data_persists_across_opens() {
        let dir = std::env::temp_dir().join(format!("tmploc-test-{}", std::process::id()));
        let path = dir.join("t.db");
        {
            let s = Storage::open(&path).unwrap();
            s.record_use("x", 5).unwrap();
        }
        let s = Storage::open(&path).unwrap();
        assert_eq!(s.all().unwrap()["x"].count, 1);
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }
}
