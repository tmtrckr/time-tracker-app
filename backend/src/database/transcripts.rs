//! Transcript sessions and segments. Times are epoch milliseconds (the only tables that are); deletes are hard deletes.

use super::common::{Database, OptionalExtension};
use rusqlite::{params, Result, Row};
use serde::Serialize;
use std::collections::HashMap;
use tt_capture_proto::Source;

/// How far past an activity's recorded duration a segment still belongs to it: the tracker saves durations every few seconds.
const ACTIVITY_SLACK_SEC: i64 = 10;

#[derive(Debug, Clone, Copy)]
pub struct NewSegment<'a> {
    pub session_id: i64,
    pub seq: u64,
    pub source: Source,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub text: &'a str,
    pub lang: &'a str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TranscriptSegment {
    pub id: i64,
    pub session_id: i64,
    pub seq: i64,
    pub source: Source,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub text: String,
    pub lang: String,
    pub activity_id: Option<i64>,
}

/// Segments that started in `[start_ms, end_ms)`, oldest first.
#[derive(Debug, Clone, Default)]
pub struct SegmentQuery {
    pub start_ms: i64,
    pub end_ms: i64,
    pub source: Option<Source>,
    pub activity_id: Option<i64>,
    /// `(started_at_ms, id)` of the last segment of the previous page.
    pub after: Option<(i64, i64)>,
    pub limit: usize,
}

fn segment_from_row(row: &Row) -> Result<TranscriptSegment> {
    let source: String = row.get(3)?;
    Ok(TranscriptSegment {
        id: row.get(0)?,
        session_id: row.get(1)?,
        seq: row.get(2)?,
        // The column's CHECK constraint admits nothing but 'mic' and 'system'.
        source: Source::parse(&source).unwrap_or(Source::System),
        started_at_ms: row.get(4)?,
        ended_at_ms: row.get(5)?,
        text: row.get(6)?,
        lang: row.get(7)?,
        activity_id: row.get(8)?,
    })
}

impl Database {
    pub fn start_session(&self, model_id: &str, mic_device: Option<&str>, system_device: Option<&str>, at_ms: i64) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO transcript_sessions (started_at_ms, model_id, mic_device, system_device) VALUES (?, ?, ?, ?)",
            params![at_ms, model_id, mic_device, system_device],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn end_session(&self, id: i64, at_ms: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("UPDATE transcript_sessions SET ended_at_ms = ? WHERE id = ?", params![at_ms, id])?;
        Ok(())
    }

    /// Stores a segment, linked to the activity that was in the foreground when it started (none while idle or untracked).
    pub fn insert_segment(&self, segment: NewSegment) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        let started_sec = segment.started_at_ms.div_euclid(1000);
        let activity_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM activities WHERE is_idle = 0 AND started_at <= ?1 AND started_at + duration_sec + ?2 >= ?1
                 ORDER BY started_at DESC LIMIT 1",
                params![started_sec, ACTIVITY_SLACK_SEC],
                |row| row.get(0),
            )
            .optional()?;
        conn.execute(
            "INSERT INTO transcript_segments (session_id, seq, source, started_at_ms, ended_at_ms, text, lang, activity_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                segment.session_id,
                segment.seq as i64,
                segment.source.as_str(),
                segment.started_at_ms,
                segment.ended_at_ms,
                segment.text,
                segment.lang,
                activity_id
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_segments(&self, query: &SegmentQuery) -> Result<Vec<TranscriptSegment>> {
        let conn = self.conn.lock().unwrap();
        let (after_ms, after_id) = query.after.unwrap_or((i64::MIN, i64::MIN));
        let mut stmt = conn.prepare(
            "SELECT id, session_id, seq, source, started_at_ms, ended_at_ms, text, lang, activity_id
             FROM transcript_segments
             WHERE started_at_ms >= ?1 AND started_at_ms < ?2
               AND (?3 IS NULL OR source = ?3)
               AND (?4 IS NULL OR activity_id = ?4)
               AND (started_at_ms, id) > (?5, ?6)
             ORDER BY started_at_ms, id
             LIMIT ?7",
        )?;
        let rows = stmt.query_map(
            params![
                query.start_ms,
                query.end_ms,
                query.source.map(Source::as_str),
                query.activity_id,
                after_ms,
                after_id,
                i64::try_from(query.limit).unwrap_or(i64::MAX)
            ],
            segment_from_row,
        )?;
        rows.collect()
    }

    /// Activity id -> number of segments, for segments that started in `[start_ms, end_ms)`.
    pub fn segment_counts_by_activity(&self, start_ms: i64, end_ms: i64) -> Result<HashMap<i64, i64>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT activity_id, COUNT(*) FROM transcript_segments
             WHERE started_at_ms >= ? AND started_at_ms < ? AND activity_id IS NOT NULL GROUP BY activity_id",
        )?;
        let rows = stmt.query_map(params![start_ms, end_ms], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect()
    }

    pub fn delete_session(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        tx.execute("DELETE FROM transcript_segments WHERE session_id = ?", params![id])?;
        tx.execute("DELETE FROM transcript_sessions WHERE id = ?", params![id])?;
        tx.commit()
    }

    /// The time a session covers, for its saved audio; `None` when there is no such session. A session that was never
    /// ended (still open, or the app died) reaches to the next one.
    pub fn session_span(&self, id: i64) -> Result<Option<(i64, i64)>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT MIN(s.started_at_ms, COALESCE(MIN(g.started_at_ms), s.started_at_ms)),
                    MAX(COALESCE(s.ended_at_ms,
                                 (SELECT MIN(n.started_at_ms) - 1 FROM transcript_sessions n
                                  WHERE n.started_at_ms > s.started_at_ms),
                                 9223372036854775807),
                        COALESCE(MAX(g.started_at_ms), s.started_at_ms))
             FROM transcript_sessions s LEFT JOIN transcript_segments g ON g.session_id = s.id
             WHERE s.id = ? GROUP BY s.id",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
    }

    pub fn delete_all_transcripts(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        tx.execute("DELETE FROM transcript_segments", [])?;
        tx.execute("DELETE FROM transcript_sessions", [])?;
        tx.commit()
    }

    /// Deletes segments that started before `older_than_ms`, and sessions that ended before it and have nothing left.
    pub fn purge_transcripts(&self, older_than_ms: i64) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let purged = tx.execute("DELETE FROM transcript_segments WHERE started_at_ms < ?", params![older_than_ms])?;
        tx.execute(
            "DELETE FROM transcript_sessions WHERE ended_at_ms < ?
             AND id NOT IN (SELECT session_id FROM transcript_segments)",
            params![older_than_ms],
        )?;
        tx.commit()?;
        Ok(purged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::config::retention_cutoff_ms;
    use rusqlite::Connection;
    use std::sync::Mutex;

    const DAY_MS: i64 = 86_400_000;

    fn database() -> Database {
        let db = Database { conn: Mutex::new(Connection::open_in_memory().unwrap()) };
        db.init().unwrap();
        db
    }

    fn count(db: &Database, table: &str) -> i64 {
        db.conn.lock().unwrap().query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    }

    fn has_v14(db: &Database) -> bool {
        let conn = db.conn.lock().unwrap();
        let tables: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name IN
                 ('transcript_sessions','transcript_segments','mcp_audit','idx_segments_started','idx_segments_activity')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let version: i64 = conn
            .query_row("SELECT CAST(value AS INTEGER) FROM settings WHERE key = 'schema_version'", [], |r| r.get(0))
            .unwrap();
        tables == 5 && version == 14
    }

    fn segment(db: &Database, session_id: i64, source: Source, at_ms: i64, text: &str) -> i64 {
        db.insert_segment(NewSegment {
            session_id,
            seq: 0,
            source,
            started_at_ms: at_ms,
            ended_at_ms: at_ms + 900,
            text,
            lang: "en",
        })
        .unwrap()
    }

    fn everything(db: &Database) -> Vec<TranscriptSegment> {
        db.list_segments(&SegmentQuery { start_ms: 0, end_ms: i64::MAX, limit: 100, ..Default::default() }).unwrap()
    }

    fn activity(db: &Database, started_at: i64, duration: i64, idle: bool) -> i64 {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO activities (app_name, started_at, duration_sec, is_idle) VALUES ('app', ?, ?, ?)",
            params![started_at, duration, idle],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn migrates_v13_database() {
        let db = database();
        {
            let conn = db.conn.lock().unwrap();
            conn.execute_batch(
                "DROP TABLE transcript_sessions; DROP TABLE transcript_segments; DROP TABLE mcp_audit;
                 UPDATE settings SET value = '13' WHERE key = 'schema_version';
                 INSERT INTO activities (app_name, started_at, duration_sec) VALUES ('kept', 1, 1);",
            )
            .unwrap();
            db.migrate(&conn).unwrap();
        }
        assert!(has_v14(&db));
        assert_eq!(count(&db, "activities"), 1);
    }

    #[test]
    fn fresh_database_has_tables() {
        assert!(has_v14(&database()));
    }

    #[test]
    fn segment_joins_foreground_activity() {
        let db = database();
        let first = activity(&db, 100, 50, false);
        let second = activity(&db, 150, 20, false);
        activity(&db, 300, 100, true);
        let session = db.start_session("m", None, None, 0).unwrap();
        segment(&db, session, Source::Mic, 120_500, "inside the first");
        segment(&db, session, Source::System, 178_000, "just past the saved duration of the second");
        segment(&db, session, Source::Mic, 250_000, "between activities");
        segment(&db, session, Source::Mic, 320_000, "while idle");
        let joined: Vec<Option<i64>> = everything(&db).iter().map(|s| s.activity_id).collect();
        assert_eq!(joined, vec![Some(first), Some(second), None, None]);
        assert_eq!(db.segment_counts_by_activity(0, 200_000).unwrap(), HashMap::from([(first, 1), (second, 1)]));
    }

    #[test]
    fn list_filters_and_pages() {
        let db = database();
        let session = db.start_session("m", Some("mic"), None, 0).unwrap();
        for (at, source) in [(10, Source::Mic), (20, Source::System), (20, Source::Mic), (30, Source::Mic)] {
            segment(&db, session, source, at, "x");
        }
        let query = SegmentQuery { start_ms: 10, end_ms: 30, limit: 2, ..Default::default() };
        let page = db.list_segments(&query).unwrap();
        assert_eq!(page.iter().map(|s| s.started_at_ms).collect::<Vec<_>>(), vec![10, 20]);
        let last = &page[1];
        let next = db.list_segments(&SegmentQuery { after: Some((last.started_at_ms, last.id)), ..query.clone() }).unwrap();
        assert_eq!(next.iter().map(|s| s.source).collect::<Vec<_>>(), vec![Source::Mic], "same instant, later id; end excluded");
        let mine = db.list_segments(&SegmentQuery { source: Some(Source::System), ..query }).unwrap();
        assert_eq!(mine.len(), 1);
    }

    #[test]
    fn purge_respects_days_and_zero() {
        let db = database();
        let now = 100 * DAY_MS;
        let old = db.start_session("m", None, None, now - 40 * DAY_MS).unwrap();
        segment(&db, old, Source::Mic, now - 40 * DAY_MS, "old");
        db.end_session(old, now - 39 * DAY_MS).unwrap();
        let open = db.start_session("m", None, None, now - 40 * DAY_MS).unwrap();
        segment(&db, open, Source::Mic, now - DAY_MS, "recent");

        assert_eq!(retention_cutoff_ms(0, now), None, "0 keeps forever");
        let cutoff = retention_cutoff_ms(30, now).unwrap();
        assert_eq!(db.purge_transcripts(cutoff).unwrap(), 1);
        assert_eq!(everything(&db).iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), vec!["recent"]);
        assert_eq!(count(&db, "transcript_sessions"), 1, "the emptied ended session goes, the open one stays");
    }

    #[test]
    fn delete_session_and_all() {
        let db = database();
        let a = db.start_session("m", None, None, 0).unwrap();
        let b = db.start_session("m", None, None, 0).unwrap();
        segment(&db, a, Source::Mic, 1, "a");
        segment(&db, b, Source::Mic, 2, "b");
        db.delete_session(a).unwrap();
        assert_eq!(everything(&db).iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), vec!["b"]);
        assert_eq!(count(&db, "transcript_sessions"), 1);
        db.delete_all_transcripts().unwrap();
        assert_eq!((count(&db, "transcript_segments"), count(&db, "transcript_sessions")), (0, 0));
    }
}
