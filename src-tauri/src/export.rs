//! Save a chat as a plain Markdown file, and how much room LocalHeart uses.

use crate::db::{Conversation, Message};
use std::path::{Path, PathBuf};

/// The chat as Markdown. Help cards and empty turns are left out.
pub fn markdown(conv: &Conversation, brain: Option<&str>, msgs: &[Message]) -> String {
    let mut out = format!("# {}\n\n", one_line(&conv.title));
    if let Some(b) = brain {
        out.push_str(&format!("_Chat with {} in LocalHeart_\n\n", one_line(b)));
    }
    for m in msgs {
        if m.meta.as_deref() == Some("help") || m.content.trim().is_empty() {
            continue;
        }
        let who = if m.role == "user" {
            "You"
        } else {
            brain.unwrap_or("AI")
        };
        out.push_str(&format!("**{}**\n\n{}\n\n", one_line(who), m.content.trim()));
        let sources = m.web.iter().flat_map(|w| &w.sources);
        let list: Vec<String> = sources
            .enumerate()
            .map(|(i, s)| format!("[{}] {} <{}>", i + 1, one_line(&s.title), s.url))
            .collect();
        if !list.is_empty() {
            out.push_str(&format!("Sources:\n\n{}\n\n", list.join("  \n")));
        }
    }
    out.trim_end().to_string() + "\n"
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Always a .md file, whatever name was typed.
pub fn md_path(path: &str) -> PathBuf {
    let mut p = PathBuf::from(path);
    if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("md")) != Some(true) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        p.set_file_name(format!("{}.md", if name.is_empty() { "Chat" } else { &name }));
    }
    p
}

/// A file name for the save dialog, from the chat's title.
pub fn file_name(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { ' ' })
        .collect();
    let clean = one_line(&clean);
    let short: String = clean.chars().take(60).collect();
    format!("{}.md", if short.trim().is_empty() { "Chat" } else { short.trim() })
}

/// Bytes used under a folder. Links are not followed.
pub fn size_of(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size_of(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: &str, content: &str, meta: Option<&str>) -> Message {
        Message {
            id: 0,
            role: role.into(),
            content: content.into(),
            meta: meta.map(Into::into),
            web: None,
        }
    }

    #[test]
    fn chat_as_markdown() {
        let conv = Conversation {
            id: "c".into(),
            title: "Why is\nthe sky blue?".into(),
            model_id: None,
            updated_at: 0,
        };
        let md = markdown(
            &conv,
            Some("Sunny"),
            &[
                msg("user", "Why is the sky blue?", None),
                msg("assistant", "", Some("help")),
                msg("assistant", " Light scatters. \n", Some("Qwen3 · 12 words/s")),
            ],
        );
        assert_eq!(
            md,
            "# Why is the sky blue?\n\n_Chat with Sunny in LocalHeart_\n\n**You**\n\nWhy is the sky blue?\n\n**Sunny**\n\nLight scatters.\n"
        );
    }

    #[test]
    fn web_sources_are_saved_too() {
        let conv = Conversation { id: "c".into(), title: "T".into(), model_id: None, updated_at: 0 };
        let mut m = msg("assistant", "Yes [1].", None);
        m.web = Some(crate::web::Looked {
            sources: vec![crate::web::Source { title: "A page".into(), url: "https://example.com/".into() }],
            ..Default::default()
        });
        let md = markdown(&conv, None, &[m]);
        assert!(md.ends_with("Yes [1].\n\nSources:\n\n[1] A page <https://example.com/>\n"), "{md}");
    }

    #[test]
    fn always_saves_markdown() {
        assert_eq!(md_path("/a/chat"), PathBuf::from("/a/chat.md"));
        assert_eq!(md_path("/a/chat.MD"), PathBuf::from("/a/chat.MD"));
        assert_eq!(md_path("/a/chat.exe"), PathBuf::from("/a/chat.exe.md"));
        assert_eq!(md_path("/a/.bashrc"), PathBuf::from("/a/.bashrc.md"));
    }

    #[test]
    fn safe_file_names() {
        assert_eq!(file_name("Why is the sky blue?"), "Why is the sky blue.md");
        assert_eq!(file_name("../../etc/passwd"), "etc passwd.md");
        assert_eq!(file_name("???"), "Chat.md");
    }

    #[test]
    fn folder_size() {
        let d = std::env::temp_dir().join(format!("lh-size-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a")).unwrap();
        std::fs::write(d.join("x"), [0u8; 10]).unwrap();
        std::fs::write(d.join("a/y"), [0u8; 5]).unwrap();
        assert_eq!(size_of(&d), 15);
        assert_eq!(size_of(&d.join("missing")), 0);
        std::fs::remove_dir_all(d).unwrap();
    }
}
