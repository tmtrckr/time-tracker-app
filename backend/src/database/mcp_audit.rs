//! The log of every MCP call, refused ones included.

use super::common::Database;
use rusqlite::{params, Result};
use serde::Serialize;

/// Only the newest entries are kept.
const KEEP: i64 = 5000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AuditEntry {
    pub at_ms: i64,
    pub tool: String,
    /// Keys, numbers, times and enums only: no free text.
    pub args_summary: String,
    pub result_bytes: i64,
    pub outcome: String,
}

impl Database {
    pub fn insert_audit(&self, entry: &AuditEntry) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO mcp_audit (at_ms, tool, args_summary, result_bytes, outcome) VALUES (?, ?, ?, ?, ?)",
            params![entry.at_ms, entry.tool, entry.args_summary, entry.result_bytes, entry.outcome],
        )?;
        // Ids only grow (AUTOINCREMENT) and rows are only removed here, from the old end.
        conn.execute("DELETE FROM mcp_audit WHERE id <= ?", params![conn.last_insert_rowid() - KEEP])?;
        Ok(())
    }

    /// Newest first.
    pub fn list_audit(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT at_ms, tool, args_summary, result_bytes, outcome FROM mcp_audit ORDER BY id DESC LIMIT ?",
        )?;
        let rows = stmt.query_map(params![i64::try_from(limit).unwrap_or(i64::MAX)], |row| {
            Ok(AuditEntry {
                at_ms: row.get(0)?,
                tool: row.get(1)?,
                args_summary: row.get(2)?,
                result_bytes: row.get(3)?,
                outcome: row.get(4)?,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::sync::Mutex;

    #[test]
    fn keeps_only_the_newest_entries() {
        let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
        db.init().unwrap();
        for at_ms in 0..KEEP + 3 {
            db.insert_audit(&AuditEntry {
                at_ms,
                tool: "get_status".into(),
                args_summary: "{}".into(),
                result_bytes: 1,
                outcome: "ok".into(),
            })
            .unwrap();
        }
        let all = db.list_audit(usize::MAX).unwrap();
        assert_eq!(all.len() as i64, KEEP);
        assert_eq!((all[0].at_ms, all[all.len() - 1].at_ms), (KEEP + 2, 3));
    }
}
