//! One local SQLite file. Nothing here ever leaves the computer.

use crate::web::Looked;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let c = Connection::open(path)?;
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA foreign_keys=ON;
         CREATE TABLE IF NOT EXISTS models(
           id TEXT PRIMARY KEY, catalog_id TEXT, name TEXT NOT NULL, real TEXT NOT NULL,
           source TEXT NOT NULL, repo TEXT NOT NULL, file TEXT NOT NULL, quant TEXT NOT NULL,
           size INTEGER NOT NULL, sha256 TEXT, url TEXT NOT NULL, path TEXT NOT NULL,
           license TEXT NOT NULL, license_accepted_at INTEGER, color TEXT NOT NULL,
           family INTEGER NOT NULL DEFAULT 0, params REAL NOT NULL,
           status TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0,
           last_used_at INTEGER, created_at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS conversations(
           id TEXT PRIMARY KEY, title TEXT NOT NULL, model_id TEXT,
           created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS messages(
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
           role TEXT NOT NULL, content TEXT NOT NULL, meta TEXT, created_at INTEGER NOT NULL);
         CREATE INDEX IF NOT EXISTS messages_conv ON messages(conversation_id, id);
         CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
         UPDATE models SET status='paused' WHERE status IN ('downloading','verifying');",
    )?;
    // Added in 0.1.16. A database that already has them says no, which is fine.
    for add in [
        "ALTER TABLE messages ADD COLUMN web TEXT",
        "ALTER TABLE models ADD COLUMN released TEXT",
    ] {
        let _ = c.execute(add, []);
    }
    Ok(c)
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------- settings ----------

pub fn get<T: for<'a> Deserialize<'a>>(c: &Connection, key: &str) -> Option<T> {
    let v: Option<String> = c
        .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()
        .ok()
        .flatten();
    v.and_then(|s| serde_json::from_str(&s).ok())
}

pub fn del(c: &Connection, key: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM settings WHERE key=?1", [key])?;
    Ok(())
}

pub fn set<T: Serialize>(c: &Connection, key: &str, value: &T) -> rusqlite::Result<()> {
    let s = serde_json::to_string(value).unwrap_or_else(|_| "null".into());
    c.execute(
        "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, s],
    )?;
    Ok(())
}

// ---------- models ----------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LocalModel {
    pub id: String,
    pub catalog_id: Option<String>,
    pub name: String,
    pub real: String,
    pub source: String,
    pub repo: String,
    pub file: String,
    pub quant: String,
    pub size: u64,
    pub sha256: Option<String>,
    pub url: String,
    pub path: String,
    pub license: String,
    pub color: String,
    pub family: bool,
    pub params: f64,
    pub status: String,
    pub done: u64,
    pub last_used_at: Option<i64>,
    /// When a brain found by search was put online, "2025-04".
    pub released: Option<String>,
}

const MODEL_COLS: &str = "id,catalog_id,name,real,source,repo,file,quant,size,sha256,url,path,license,color,family,params,status,done,last_used_at,released";

fn row_model(r: &rusqlite::Row) -> rusqlite::Result<LocalModel> {
    Ok(LocalModel {
        id: r.get(0)?,
        catalog_id: r.get(1)?,
        name: r.get(2)?,
        real: r.get(3)?,
        source: r.get(4)?,
        repo: r.get(5)?,
        file: r.get(6)?,
        quant: r.get(7)?,
        size: r.get::<_, i64>(8)? as u64,
        sha256: r.get(9)?,
        url: r.get(10)?,
        path: r.get(11)?,
        license: r.get(12)?,
        color: r.get(13)?,
        family: r.get::<_, i64>(14)? != 0,
        params: r.get(15)?,
        status: r.get(16)?,
        done: r.get::<_, i64>(17)? as u64,
        last_used_at: r.get(18)?,
        released: r.get(19)?,
    })
}

pub fn models(c: &Connection) -> rusqlite::Result<Vec<LocalModel>> {
    let mut st = c.prepare(&format!(
        "SELECT {MODEL_COLS} FROM models ORDER BY COALESCE(last_used_at, created_at) DESC"
    ))?;
    let rows = st.query_map([], row_model)?;
    rows.collect()
}

pub fn model(c: &Connection, id: &str) -> Option<LocalModel> {
    c.query_row(
        &format!("SELECT {MODEL_COLS} FROM models WHERE id=?1"),
        [id],
        row_model,
    )
    .optional()
    .ok()
    .flatten()
}

/// The download of exactly this file, if there is one.
pub fn find_model(c: &Connection, source: &str, repo: &str, file: &str) -> Option<LocalModel> {
    c.query_row(
        &format!("SELECT {MODEL_COLS} FROM models WHERE source=?1 AND repo=?2 AND file=?3"),
        [source, repo, file],
        row_model,
    )
    .optional()
    .ok()
    .flatten()
}

pub fn insert_model(c: &Connection, m: &LocalModel) -> rusqlite::Result<()> {
    c.execute(
        "INSERT OR REPLACE INTO models(id,catalog_id,name,real,source,repo,file,quant,size,sha256,url,path,
           license,license_accepted_at,color,family,params,status,done,created_at,released)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
        params![
            m.id, m.catalog_id, m.name, m.real, m.source, m.repo, m.file, m.quant, m.size as i64,
            m.sha256, m.url, m.path, m.license, now(), m.color, m.family as i64, m.params,
            m.status, m.done as i64, now(), m.released
        ],
    )?;
    Ok(())
}

pub fn set_status(c: &Connection, id: &str, status: &str, done: u64) {
    let _ = c.execute(
        "UPDATE models SET status=?2, done=?3 WHERE id=?1",
        params![id, status, done as i64],
    );
}

pub fn set_path(c: &Connection, id: &str, path: &Path) {
    let _ = c.execute(
        "UPDATE models SET path=?2 WHERE id=?1",
        params![id, path.to_string_lossy()],
    );
}

pub fn touch_model(c: &Connection, id: &str) {
    let _ = c.execute(
        "UPDATE models SET last_used_at=?2 WHERE id=?1",
        params![id, now()],
    );
}

pub fn delete_model(c: &Connection, id: &str) {
    let _ = c.execute("DELETE FROM models WHERE id=?1", [id]);
}

// ---------- conversations ----------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub model_id: Option<String>,
    pub updated_at: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub meta: Option<String>,
    /// What was looked up on the web for this answer.
    pub web: Option<Looked>,
}

pub fn conversations(c: &Connection) -> rusqlite::Result<Vec<Conversation>> {
    let mut st = c.prepare(
        "SELECT id,title,model_id,updated_at FROM conversations ORDER BY updated_at DESC LIMIT 500",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Conversation {
            id: r.get(0)?,
            title: r.get(1)?,
            model_id: r.get(2)?,
            updated_at: r.get(3)?,
        })
    })?;
    rows.collect()
}

pub fn messages(c: &Connection, conv: &str) -> rusqlite::Result<Vec<Message>> {
    let mut st = c.prepare(
        "SELECT id,role,content,meta,web FROM messages WHERE conversation_id=?1 ORDER BY id",
    )?;
    let rows = st.query_map([conv], |r| {
        Ok(Message {
            id: r.get(0)?,
            role: r.get(1)?,
            content: r.get(2)?,
            meta: r.get(3)?,
            web: r
                .get::<_, Option<String>>(4)?
                .and_then(|s| serde_json::from_str(&s).ok()),
        })
    })?;
    rows.collect()
}

pub fn ensure_conversation(
    c: &Connection,
    id: &str,
    title: &str,
    model: &str,
) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO conversations(id,title,model_id,created_at,updated_at) VALUES(?1,?2,?3,?4,?4)
         ON CONFLICT(id) DO UPDATE SET model_id=excluded.model_id, updated_at=excluded.updated_at",
        params![id, title, model, now()],
    )?;
    Ok(())
}

pub fn add_message(
    c: &Connection,
    conv: &str,
    role: &str,
    content: &str,
    meta: Option<&str>,
) -> rusqlite::Result<()> {
    add_message_with(c, conv, role, content, meta, None)
}

/// A message, with what was looked up on the web for it.
pub fn add_message_with(
    c: &Connection,
    conv: &str,
    role: &str,
    content: &str,
    meta: Option<&str>,
    web: Option<&Looked>,
) -> rusqlite::Result<()> {
    let web = web.and_then(|w| serde_json::to_string(w).ok());
    c.execute(
        "INSERT INTO messages(conversation_id,role,content,meta,created_at,web) VALUES(?1,?2,?3,?4,?5,?6)",
        params![conv, role, content, meta, now(), web],
    )?;
    c.execute(
        "UPDATE conversations SET updated_at=?2 WHERE id=?1",
        params![conv, now()],
    )?;
    Ok(())
}

pub fn delete_conversation(c: &Connection, id: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM conversations WHERE id=?1", [id])?;
    Ok(())
}

pub fn clear_chats(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch("DELETE FROM messages; DELETE FROM conversations;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::Source;

    /// Chats and brains from before 0.1.16 open as they were.
    #[test]
    fn older_databases_gain_the_new_columns() {
        let dir = std::env::temp_dir().join(format!("lh-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.db");
        {
            let c = open(&path).unwrap();
            c.execute_batch(
                "ALTER TABLE messages DROP COLUMN web; ALTER TABLE models DROP COLUMN released;
                 INSERT INTO conversations VALUES('c','t',NULL,1,1);
                 INSERT INTO messages(conversation_id,role,content,created_at) VALUES('c','user','Hi',1);",
            )
            .unwrap();
        }
        for _ in 0..2 {
            let c = open(&path).unwrap();
            assert_eq!(messages(&c, "c").unwrap()[0].content, "Hi");
            assert!(models(&c).unwrap().is_empty());
        }
        let c = open(&path).unwrap();
        let web = Looked {
            query: "q".into(),
            by: "Tavily".into(),
            sources: vec![Source { title: "T".into(), url: "https://example.com/".into() }],
            note: None,
        };
        add_message_with(&c, "c", "assistant", "Hello", None, Some(&web)).unwrap();
        assert_eq!(messages(&c, "c").unwrap()[1].web, Some(web));
        drop(c);
        let _ = std::fs::remove_dir_all(dir);
    }
}
