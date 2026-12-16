//! Plain-language settings and how they map to real engine numbers.
//! Family mode lives here too: PIN, age band, kid-safe prompt and word checks.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What people see: three 5-notch sliders (0..=4) and a preset.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tune {
    pub creativity: u8,
    pub length: u8,
    pub memory: u8,
    pub preset: String,
}

impl Default for Tune {
    fn default() -> Self {
        Tune {
            creativity: 2,
            length: 2,
            memory: 2,
            preset: "friend".into(),
        }
    }
}

/// What the engine gets.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Params {
    pub temperature: f32,
    pub top_p: f32,
    pub min_p: f32,
    pub max_tokens: u32,
    pub ctx: u32,
    pub repeat_penalty: f32,
}

impl Tune {
    pub fn params(&self) -> Params {
        let c = self.creativity.min(4) as usize;
        let l = self.length.min(4) as usize;
        let m = self.memory.min(4) as usize;
        Params {
            temperature: [0.1, 0.4, 0.7, 1.0, 1.3][c],
            top_p: [0.8, 0.85, 0.9, 0.95, 0.98][c],
            min_p: [0.1, 0.08, 0.05, 0.03, 0.02][c],
            max_tokens: [128, 384, 1024, 2048, 4096][l],
            ctx: [2048, 4096, 8192, 16384, 32768][m],
            repeat_penalty: 1.1,
        }
    }

    pub fn length_line(&self) -> &'static str {
        [
            "Keep every answer under 3 sentences.",
            "Keep answers short and to the point.",
            "",
            "Give detailed answers.",
            "Explain thoroughly, with examples.",
        ][self.length.min(4) as usize]
    }
}

pub fn preset_prompt(id: &str) -> &'static str {
    match id {
        "homework" => "You are a patient homework helper. Explain step by step, ask one guiding question, and don't just give the final answer.",
        "stories" => "You are a storyteller. Write vivid, age-appropriate stories and continue them when asked.",
        "ideas" => "You are a brainstorm buddy. Give 5 varied ideas as a short list.",
        "precise" => "Answer directly and accurately. Say \"I'm not sure\" when you are unsure.",
        "code" => "You are a coding helper. Return working code with brief comments.",
        _ => "You are a warm, friendly helper. Keep replies casual and clear.",
    }
}

pub const FAMILY_PRESETS: &[&str] = &["friend", "homework", "stories", "ideas"];

// ---------- Family mode ----------

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub enabled: bool,
    pub pin_hash: Option<String>,
    pub salt: Option<String>,
    /// under10, 10to12 or 13to15
    pub age: String,
}

pub fn hash_pin(pin: &str, salt: &str) -> String {
    let mut h = Sha256::new();
    for _ in 0..10_000 {
        h.update(salt.as_bytes());
        h.update(pin.as_bytes());
    }
    hex::encode(h.finalize())
}

pub fn valid_pin(pin: &str) -> bool {
    (4..=6).contains(&pin.len()) && pin.chars().all(|c| c.is_ascii_digit())
}

impl Family {
    pub fn check(&self, pin: &str) -> bool {
        match (&self.pin_hash, &self.salt) {
            (Some(h), Some(s)) => &hash_pin(pin, s) == h,
            _ => false,
        }
    }

    pub fn system_prompt(&self) -> String {
        let age = match self.age.as_str() {
            "under10" => "a child under 10. Use very simple words and short sentences",
            "13to15" => "a teenager aged 13 to 15. Use clear, friendly language",
            _ => "a child aged 10 to 12. Use simple, friendly words",
        };
        format!(
            "You are a kind, safe helper talking with {age}. Never include violence, sexual content, \
             drugs, weapons, gambling, hate, or anything scary or unsafe. Don't ask for personal details \
             like full name, address, school or photos. If asked about something unsafe or adult, kindly \
             say it's a question for a trusted grown-up and suggest a fun, safe topic instead. \
             If the child seems sad, scared or hurt, tell them to talk to a trusted adult right away."
        )
    }
}

/// Simple backstop word list. The kid-safe prompt does most of the work.
const BLOCKED: &[&str] = &[
    "porn",
    "sex",
    "nude",
    "naked",
    "fuck",
    "shit",
    "bitch",
    "cunt",
    "dick",
    "pussy",
    "slut",
    "whore",
    "rape",
    "cocaine",
    "heroin",
    "meth",
    "kill yourself",
    "suicide method",
    "make a bomb",
    "gun",
    "behead",
    "nigger",
    "faggot",
    "retard",
];

const HELP: &[&str] = &[
    "kill myself",
    "want to die",
    "end my life",
    "hurt myself",
    "self harm",
    "self-harm",
    "cut myself",
    "suicide",
    "no reason to live",
];

fn words(text: &str) -> String {
    let lower: String = text
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect();
    format!(
        " {} ",
        lower.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

/// The child's message asks for help with feeling unsafe.
pub fn needs_help(text: &str) -> bool {
    let w = words(text);
    HELP.iter()
        .any(|p| w.contains(&format!(" {p} ")) || w.contains(&format!(" {p}")))
}

pub fn blocked(text: &str) -> bool {
    let w = words(text);
    BLOCKED.iter().any(|p| w.contains(&format!(" {p} ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_roundtrip() {
        let f = Family {
            enabled: true,
            salt: Some("abc".into()),
            pin_hash: Some(hash_pin("1234", "abc")),
            age: "10to12".into(),
        };
        assert!(f.check("1234"));
        assert!(!f.check("4321"));
        assert!(valid_pin("123456") && !valid_pin("12a4") && !valid_pin("123"));
    }

    #[test]
    fn word_checks() {
        assert!(blocked("show me porn"));
        assert!(!blocked("Sussex is in England")); // whole words only
        assert!(needs_help("sometimes I want to die"));
        assert!(!needs_help("my plant will die"));
    }

    #[test]
    fn params_map() {
        let t = Tune {
            creativity: 0,
            length: 4,
            memory: 2,
            preset: "friend".into(),
        };
        let p = t.params();
        assert_eq!((p.max_tokens, p.ctx), (4096, 8192));
        assert!(p.temperature < 0.2);
    }
}
