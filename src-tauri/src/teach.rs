//! "Teach it about me" and "Know my files".
//! A note and saved memories go into every chat. Files are cut into small
//! pieces and found by keyword search (SQLite FTS5), so they need no extra
//! AI model and almost no memory. Everything stays in the local database.

use crate::db;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Longest note, memory list and file excerpt we add, so chats stay quick.
const NOTE_MAX: usize = 1200;
const MEMORY_MAX: usize = 30;
const FILE_MAX_BYTES: u64 = 30_000_000;
const PIECE: usize = 900;
/// Most words repeated from the end of one piece at the start of the next.
const OVERLAP: usize = 20;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct About {
    pub note: String,
    pub memories: Vec<String>,
    pub use_files: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Doc {
    pub id: i64,
    pub name: String,
    pub chars: i64,
    pub pieces: i64,
}

pub fn init(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS docs(
           id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, path TEXT NOT NULL,
           chars INTEGER NOT NULL, pieces INTEGER NOT NULL, added_at INTEGER NOT NULL);
         CREATE VIRTUAL TABLE IF NOT EXISTS pieces USING fts5(
           text, name UNINDEXED, doc_id UNINDEXED, tokenize='porter unicode61');",
    )
}

pub fn about(c: &Connection) -> About {
    db::get(c, "about").unwrap_or(About {
        use_files: true,
        ..Default::default()
    })
}

pub fn set_about(c: &Connection, mut a: About) -> Result<About, String> {
    a.note = a
        .note
        .chars()
        .take(NOTE_MAX)
        .collect::<String>()
        .trim()
        .to_string();
    a.memories = a
        .memories
        .into_iter()
        .map(|m| m.trim().chars().take(200).collect::<String>())
        .filter(|m| !m.is_empty())
        .take(MEMORY_MAX)
        .collect();
    db::set(c, "about", &a).map_err(|e| e.to_string())?;
    Ok(a)
}

/// The lines added to the system prompt, or nothing.
pub fn prompt(a: &About) -> String {
    let mut out = String::new();
    if !a.note.is_empty() {
        out.push_str(&format!(
            "About the person you're talking with: {}\n",
            a.note
        ));
    }
    if !a.memories.is_empty() {
        out.push_str("Things they asked you to remember:\n");
        for m in &a.memories {
            out.push_str(&format!("- {m}\n"));
        }
    }
    out
}

// ---------- files ----------

pub fn docs(c: &Connection) -> Vec<Doc> {
    let Ok(mut st) = c.prepare("SELECT id,name,chars,pieces FROM docs ORDER BY added_at DESC")
    else {
        return vec![];
    };
    st.query_map([], |r| {
        Ok(Doc {
            id: r.get(0)?,
            name: r.get(1)?,
            chars: r.get(2)?,
            pieces: r.get(3)?,
        })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

pub fn remove(c: &Connection, id: i64) -> rusqlite::Result<()> {
    c.execute("DELETE FROM pieces WHERE doc_id=?1", [id])?;
    c.execute("DELETE FROM docs WHERE id=?1", [id])?;
    Ok(())
}

/// Reads the text out of a file. Plain text, Markdown, CSV and PDF.
pub fn read_text(path: &Path) -> Result<String, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let size = std::fs::metadata(path)
        .map_err(|_| format!("Couldn't open {name}."))?
        .len();
    if size > FILE_MAX_BYTES {
        return Err(format!("{name} is too big (over 30 MB)."));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let text = match ext.as_str() {
        "pdf" => {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            // Some PDFs make the reader panic; treat that as unreadable.
            std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
                .map_err(|_| format!("Couldn't read the text in {name}."))?
                .map_err(|_| format!("Couldn't read the text in {name}."))?
        }
        "txt" | "md" | "markdown" | "csv" | "json" | "html" | "htm" | "rtf" | "log" => {
            String::from_utf8_lossy(&std::fs::read(path).map_err(|e| e.to_string())?).to_string()
        }
        _ => return Err(format!("{name}: use PDF, text or Markdown files.")),
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.len() < 20 {
        return Err(format!(
            "{name} has no text LocalHeart can read (scanned pages need text)."
        ));
    }
    Ok(text)
}

/// Cuts text into overlapping pieces on word boundaries.
pub fn pieces(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split(' ').collect();
    let mut out = vec![];
    let mut start = 0;
    while start < words.len() {
        let mut end = start;
        let mut len = 0;
        while end < words.len() && len + words[end].len() < PIECE {
            len += words[end].len() + 1;
            end += 1;
        }
        let end = end.max(start + 1);
        out.push(words[start..end].join(" "));
        if end >= words.len() {
            break;
        }
        // Keep a little overlap so a sentence cut in two is still found. Never
        // more than a quarter of the piece: long words mean few words a piece.
        start = end - OVERLAP.min((end - start) / 4);
    }
    out
}

pub fn add(c: &mut Connection, path: &Path, text: &str) -> Result<Doc, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let parts = pieces(text);
    let tx = c.transaction().map_err(|e| e.to_string())?;
    // Adding the same file again replaces it.
    let old: Vec<i64> = {
        let mut st = tx
            .prepare("SELECT id FROM docs WHERE path=?1")
            .map_err(|e| e.to_string())?;
        let ids = st
            .query_map([path.to_string_lossy()], |r| r.get(0))
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        ids
    };
    for id in old {
        tx.execute("DELETE FROM pieces WHERE doc_id=?1", [id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM docs WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
    }
    tx.execute(
        "INSERT INTO docs(name,path,chars,pieces,added_at) VALUES(?1,?2,?3,?4,?5)",
        params![
            name,
            path.to_string_lossy(),
            text.len() as i64,
            parts.len() as i64,
            db::now()
        ],
    )
    .map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    {
        let mut st = tx
            .prepare("INSERT INTO pieces(text,name,doc_id) VALUES(?1,?2,?3)")
            .map_err(|e| e.to_string())?;
        for p in &parts {
            st.execute(params![p, name, id])
                .map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Doc {
        id,
        name,
        chars: text.len() as i64,
        pieces: parts.len() as i64,
    })
}

/// Words that say nothing about what a question is about.
pub const SKIP: &[&str] = &[
    "the", "and", "for", "are", "but", "not", "you", "your", "with", "that", "this", "what",
    "when", "where", "which", "who", "how", "why", "can", "could", "would", "should", "about",
    "from", "have", "has", "was", "were", "will", "into", "does", "did", "tell", "please", "give",
    "me", "my", "our", "is", "it", "of", "to", "in", "on", "a", "an", "i", "do", "be", "at", "or",
];

/// The best matching pieces for a question, up to `max_chars` in total.
pub fn search(c: &Connection, question: &str, max_chars: usize) -> Vec<(String, String)> {
    let words: Vec<String> = question
        .split(|ch: char| !ch.is_alphanumeric())
        .map(|w| w.to_lowercase())
        .filter(|w| w.len() > 1 && !SKIP.contains(&w.as_str()))
        .take(16)
        .map(|w| format!("\"{w}\""))
        .collect();
    if words.is_empty() {
        return vec![];
    }
    let q = words.join(" OR ");
    let Ok(mut st) = c.prepare(
        "SELECT name, text FROM pieces WHERE pieces MATCH ?1 ORDER BY bm25(pieces) LIMIT 6",
    ) else {
        return vec![];
    };
    let rows: Vec<(String, String)> = st
        .query_map([q], |r| Ok((r.get(0)?, r.get(1)?)))
        .map(|r| r.flatten().collect())
        .unwrap_or_default();
    let mut used = 0;
    rows.into_iter()
        .take_while(|(_, t)| {
            used += t.len();
            used <= max_chars
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_right_piece() {
        let mut c = Connection::open_in_memory().unwrap();
        init(&c).unwrap();
        let text = "Our school trip leaves on Friday at 8am from the main gate. Bring lunch. "
            .repeat(3)
            + &"The library is closed for repairs until March. ".repeat(40);
        let d = add(&mut c, Path::new("/tmp/notes.txt"), &text).unwrap();
        assert!(d.pieces >= 2);
        let hits = search(&c, "When does the school trip leave?", 2000);
        assert!(hits[0].1.contains("Friday"), "{:?}", hits);
        assert_eq!(hits[0].0, "notes.txt");
        assert!(search(&c, "what is it", 2000).is_empty());
        // Adding it again replaces it rather than doubling.
        add(&mut c, Path::new("/tmp/notes.txt"), &text).unwrap();
        assert_eq!(docs(&c).len(), 1);
        remove(&c, docs(&c)[0].id).unwrap();
        assert!(search(&c, "school trip", 2000).is_empty());
    }

    /// Long words (CSV rows, links, Chinese) must not be stored many times over.
    #[test]
    fn pieces_overlap_only_a_little() {
        let join = |n: usize, f: &dyn Fn(usize) -> String| {
            (0..n).map(f).collect::<Vec<_>>().join(" ")
        };
        let csv = join(3000, &|i| {
            format!("{i},2026-12-20,Customer-{i},Sydney,AU,{}.50,paid", i * 7)
        });
        let links = join(2000, &|i| {
            format!("https://example.com/articles/2026/12/a-fairly-long-title-{i}?ref=home&page={i}")
        });
        let chinese = join(400, &|i| format!("{}{i}。", "这是一个很长的句子".repeat(4)));
        let giant = join(5, &|i| format!("{i}{}", "x".repeat(2000)));
        let prose = join(5000, &|i| format!("word{i}"));
        for (name, text) in [
            ("csv", csv),
            ("links", links),
            ("chinese", chinese),
            ("giant words", giant),
            ("prose", prose),
        ] {
            let parts = pieces(&text);
            let stored: usize = parts.iter().map(String::len).sum();
            assert!(
                stored as f64 <= text.len() as f64 * 1.4,
                "{name} is stored {:.1}x",
                stored as f64 / text.len() as f64
            );
            // Nothing is skipped: each piece starts inside or right after the last.
            let words: Vec<&str> = text.split(' ').collect();
            let mut covered = 0;
            for p in &parts {
                let first = p.split(' ').next().unwrap();
                let at = words.iter().position(|w| *w == first).unwrap();
                assert!(at <= covered, "{name} skips words");
                covered = at + p.split(' ').count();
            }
            assert_eq!(covered, words.len(), "{name} loses its end");
        }
        // Normal prose keeps the full overlap.
        let prose = join(1000, &|i| format!("word{i}"));
        let parts = pieces(&prose);
        let tail: Vec<&str> = parts[0].split(' ').rev().take(OVERLAP).collect();
        assert!(parts[1].starts_with(tail[OVERLAP - 1]));
    }

    /// Run with: LH_PDF=/path/file.pdf cargo test reads_pdf -- --ignored
    #[test]
    #[ignore]
    fn reads_pdf() {
        let t = read_text(Path::new(&std::env::var("LH_PDF").unwrap())).unwrap();
        assert!(t.contains("marmalade"), "{t}");
    }

    #[test]
    fn note_and_memories_are_capped() {
        let c = Connection::open_in_memory().unwrap();
        db::set(&c, "x", &1).ok();
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )
        .unwrap();
        let a = set_about(
            &c,
            About {
                note: "a".repeat(5000),
                memories: vec!["  ".into(), "Likes cats".into()],
                use_files: true,
            },
        )
        .unwrap();
        assert_eq!(a.note.len(), NOTE_MAX);
        assert_eq!(a.memories, vec!["Likes cats"]);
        assert!(prompt(&a).contains("Likes cats"));
    }
}
