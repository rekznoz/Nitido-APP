//! Local operation history (SQLite).
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Operation {
    pub id: i64,
    /// Seconds since 1970.
    pub time: i64,
    pub kind: String,
    pub target: String,
    pub detail: String,
    pub files: i64,
    pub bytes: i64,
    pub skipped: i64,
    pub reversible: bool,
    #[serde(skip)]
    pub previous: Option<String>,
    pub reverted: bool,
}

pub struct History(Connection);

impl History {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let connection = Connection::open(path)?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY, time INTEGER NOT NULL, kind TEXT NOT NULL,
                target TEXT NOT NULL, detail TEXT NOT NULL, files INTEGER NOT NULL,
                bytes INTEGER NOT NULL, skipped INTEGER NOT NULL, reversible INTEGER NOT NULL,
                previous TEXT, reverted INTEGER NOT NULL DEFAULT 0);",
        )?;
        Ok(Self(connection))
    }

    pub fn add(&self, op: &Operation) -> rusqlite::Result<i64> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        self.0.execute(
            "INSERT INTO operations (time, kind, target, detail, files, bytes, skipped, reversible, previous)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![now, op.kind, op.target, op.detail, op.files, op.bytes, op.skipped, op.reversible, op.previous],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn latest(&self, limit: u32) -> rusqlite::Result<Vec<Operation>> {
        self.query("ORDER BY id DESC LIMIT ?1", params![limit])
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Operation>> {
        Ok(self.query("WHERE id = ?1", params![id])?.pop())
    }

    pub fn mark_reverted(&self, id: i64) -> rusqlite::Result<()> {
        self.0
            .execute("UPDATE operations SET reverted = 1 WHERE id = ?1", [id])
            .map(|_| ())
    }

    pub fn remove(&self, id: i64) -> rusqlite::Result<()> {
        self.0
            .execute("DELETE FROM operations WHERE id = ?1", [id])
            .map(|_| ())
    }

    fn query(
        &self,
        clause: &str,
        values: impl rusqlite::Params,
    ) -> rusqlite::Result<Vec<Operation>> {
        let sql = format!(
            "SELECT id, time, kind, target, detail, files, bytes, skipped, reversible, previous, reverted
             FROM operations {clause}"
        );
        let mut statement = self.0.prepare(&sql)?;
        let rows = statement.query_map(values, |r| {
            Ok(Operation {
                id: r.get(0)?,
                time: r.get(1)?,
                kind: r.get(2)?,
                target: r.get(3)?,
                detail: r.get(4)?,
                files: r.get(5)?,
                bytes: r.get(6)?,
                skipped: r.get(7)?,
                reversible: r.get(8)?,
                previous: r.get(9)?,
                reverted: r.get(10)?,
            })
        })?;
        rows.collect()
    }
}
