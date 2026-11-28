use crate::session::Workspace;
use anyhow::Result;
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use uuid::Uuid;

/// Local SQLite + FTS5 full-text message search & crash-safe draft journal.
pub struct SearchIndex {
    conn: Connection,
}

impl SearchIndex {
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self> {
        if let Some(parent) = db_path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
                 session_id UNINDEXED,
                 workspace_id UNINDEXED,
                 title,
                 body
             );
             CREATE TABLE IF NOT EXISTS drafts (
                 session_id TEXT PRIMARY KEY,
                 text TEXT NOT NULL
             );",
        )?;
        Ok(Self { conn })
    }

    pub fn reindex_workspaces(&mut self, workspaces: &[Workspace]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM messages_fts", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO messages_fts (session_id, workspace_id, title, body) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for ws in workspaces {
                let ws_id = ws.id.to_string();
                for sess in &ws.sessions {
                    let sess_id = sess.id.to_string();
                    let body = sess
                        .messages
                        .iter()
                        .map(|m| m.raw_markdown.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    stmt.execute(params![sess_id, ws_id, sess.title, body])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Returns matching session IDs via SQLite FTS5 prefix search (falls back cleanly on syntax chars).
    pub fn search_sessions(&self, raw_query: &str) -> HashSet<Uuid> {
        let sanitized: String = raw_query
            .chars()
            .map(|c| if c.is_alphanumeric() || c as u32 > 127 { c } else { ' ' })
            .collect();
        let terms: Vec<String> = sanitized
            .split_whitespace()
            .map(|t| format!("{}*", t))
            .collect();
        if terms.is_empty() {
            return HashSet::new();
        }
        let fts_query = terms.join(" ");
        let mut results = HashSet::new();
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT session_id FROM messages_fts WHERE messages_fts MATCH ?1 LIMIT 50")
            && let Ok(rows) = stmt.query_map(params![fts_query], |row| row.get::<_, String>(0))
        {
            for id_str in rows.flatten() {
                if let Ok(uuid) = Uuid::parse_str(&id_str) {
                    results.insert(uuid);
                }
            }
        }
        results
    }

    pub fn load_drafts(&self) -> HashMap<Uuid, String> {
        let mut map = HashMap::new();
        if let Ok(mut stmt) = self.conn.prepare("SELECT session_id, text FROM drafts")
            && let Ok(rows) = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
        {
            for (k, v) in rows.flatten() {
                if let Ok(uuid) = Uuid::parse_str(&k)
                    && !v.is_empty()
                {
                    map.insert(uuid, v);
                }
            }
        }
        map
    }

    pub fn save_draft(&self, session_id: Uuid, text: &str) -> Result<()> {
        if text.is_empty() {
            self.conn.execute(
                "DELETE FROM drafts WHERE session_id = ?1",
                params![session_id.to_string()],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO drafts (session_id, text) VALUES (?1, ?2)
                 ON CONFLICT(session_id) DO UPDATE SET text = excluded.text",
                params![session_id.to_string(), text],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::seed_demo_workspaces;

    #[test]
    fn fts5_search_and_draft_roundtrip() {
        let db = std::env::temp_dir().join(format!("open-harness-fts-{}.db", Uuid::new_v4()));
        let mut idx = SearchIndex::open(&db).unwrap();
        let workspaces = seed_demo_workspaces();
        idx.reindex_workspaces(&workspaces).unwrap();

        let hits = idx.search_sessions("RSInfer");
        assert!(!hits.is_empty());

        let sid = workspaces[0].sessions[0].id;
        idx.save_draft(sid, "unfinished prompt").unwrap();
        let drafts = idx.load_drafts();
        assert_eq!(drafts.get(&sid).map(String::as_str), Some("unfinished prompt"));

        idx.save_draft(sid, "").unwrap();
        assert!(!idx.load_drafts().contains_key(&sid));

        let _ = std::fs::remove_file(db);
    }
}
