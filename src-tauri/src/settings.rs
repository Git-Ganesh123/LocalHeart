//! Plain-language settings and how they map to real engine numbers.
//! Family mode lives here too: PIN, age band, kid-safe prompt and word checks.

use crate::catalog::Best;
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
    pub top_k: u32,
    pub max_tokens: u32,
    pub ctx: u32,
    pub repeat_penalty: f32,
    /// Who recommends this brain's settings, when we know them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maker: Option<String>,
    /// The makers' settings are in use right now (Imagination in the middle).
    pub tuned: bool,
}

const TEMPERATURE: [f32; 5] = [0.1, 0.4, 0.7, 1.0, 1.3];
const TOP_P: [f32; 5] = [0.8, 0.85, 0.9, 0.95, 0.98];
const MIN_P: [f32; 5] = [0.1, 0.08, 0.05, 0.03, 0.02];
const TOP_K: u32 = 40;
const REPEAT_PENALTY: f32 = 1.1;

impl Tune {
    /// Engine numbers for a brain we know nothing special about.
    pub fn params(&self) -> Params {
        self.params_for(None)
    }

    /// Engine numbers for one brain. With its makers' settings, the middle of
    /// Imagination is exactly what they recommend; the notches either side
    /// lean from there towards the same careful and wild ends as any brain.
    pub fn params_for(&self, best: Option<&Best>) -> Params {
        let c = self.creativity.min(4) as usize;
        let l = self.length.min(4) as usize;
        let m = self.memory.min(4) as usize;
        let mut p = Params {
            temperature: TEMPERATURE[c],
            top_p: TOP_P[c],
            min_p: MIN_P[c],
            top_k: TOP_K,
            max_tokens: [128, 384, 1024, 2048, 4096][l],
            ctx: [2048, 4096, 8192, 16384, 32768][m],
            repeat_penalty: REPEAT_PENALTY,
            maker: None,
            tuned: false,
        };
        let Some(b) = best else { return p };
        // The catalogue is ours, but keep every number in a sane range anyway.
        let t = b.temperature.clamp(0.0, 2.0);
        let low = TEMPERATURE[0].min(t);
        let high = TEMPERATURE[4].max(t);
        p.temperature = round2(match c {
            0 => low,
            1 => (low + t) / 2.0,
            2 => t,
            3 => (t + high) / 2.0,
            _ => high,
        });
        p.repeat_penalty = b
            .repeat_penalty
            .map_or(REPEAT_PENALTY, |r| r.clamp(1.0, 1.5));
        p.maker = Some(b.by.clone());
        if c == 2 {
            p.top_p = b.top_p.clamp(0.05, 1.0);
            p.min_p = b.min_p.map_or(p.min_p, |v| v.clamp(0.0, 0.5));
            p.top_k = b.top_k.map_or(p.top_k, |k| k.clamp(1, 200));
            p.tuned = true;
        }
        p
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

fn round2(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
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
        assert_eq!((p.top_k, p.tuned, p.maker), (40, false, None));
    }

    fn qwen() -> Best {
        Best {
            temperature: 0.7,
            top_p: 0.8,
            top_k: Some(20),
            min_p: Some(0.0),
            repeat_penalty: None,
            by: "Qwen".into(),
        }
    }

    fn at(creativity: u8) -> Tune {
        Tune {
            creativity,
            ..Tune::default()
        }
    }

    #[test]
    fn middle_is_the_makers_pick() {
        let p = at(2).params_for(Some(&qwen()));
        assert_eq!(
            (p.temperature, p.top_p, p.min_p, p.top_k),
            (0.7, 0.8, 0.0, 20)
        );
        assert_eq!(p.repeat_penalty, 1.1); // not given, so ours
        assert!(p.tuned && p.maker.as_deref() == Some("Qwen"));
        // Length and memory don't depend on the brain.
        let plain = at(2).params();
        assert_eq!((p.max_tokens, p.ctx), (plain.max_tokens, plain.ctx));
    }

    #[test]
    fn other_notches_lean_from_the_makers_pick() {
        let b = Best {
            temperature: 0.15,
            top_p: 1.0,
            top_k: None,
            min_p: None,
            repeat_penalty: None,
            by: "Mistral".into(),
        };
        let t: Vec<f32> = (0..5)
            .map(|c| at(c).params_for(Some(&b)).temperature)
            .collect();
        assert_eq!(t, vec![0.1, 0.13, 0.15, 0.73, 1.3]);
        assert!(t.windows(2).all(|w| w[0] <= w[1]));
        // Off the middle, the rest is LocalHeart's own and not "tuned".
        let p = at(4).params_for(Some(&b));
        assert_eq!(
            (p.top_p, p.min_p, p.top_k, p.tuned),
            (0.98, 0.02, 40, false)
        );
        // Unset values keep LocalHeart's safe defaults even in the middle.
        let p = at(2).params_for(Some(&b));
        assert_eq!((p.top_p, p.min_p, p.top_k), (1.0, 0.05, 40));
    }

    #[test]
    fn hot_brains_stay_in_order() {
        let mut b = qwen();
        b.temperature = 1.0; // Gemma
        let t: Vec<f32> = (0..5)
            .map(|c| at(c).params_for(Some(&b)).temperature)
            .collect();
        assert_eq!(t, vec![0.1, 0.55, 1.0, 1.15, 1.3]);
    }

    #[test]
    fn wild_numbers_are_clamped() {
        let b = Best {
            temperature: 9.0,
            top_p: 7.0,
            top_k: Some(0),
            min_p: Some(-1.0),
            repeat_penalty: Some(5.0),
            by: "?".into(),
        };
        let p = at(2).params_for(Some(&b));
        assert_eq!(
            (p.temperature, p.top_p, p.top_k, p.min_p, p.repeat_penalty),
            (2.0, 1.0, 1, 0.0, 1.5)
        );
    }
}
