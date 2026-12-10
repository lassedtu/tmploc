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

const MIGRATIONS: &[&str] = &[
    // 1: usage history.
    "CREATE TABLE usage (
        id        TEXT PRIMARY KEY NOT NULL,
        count     INTEGER NOT NULL DEFAULT 0,
        last_used INTEGER NOT NULL
    ) STRICT;",
];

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
