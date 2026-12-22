//! One chat turn: build the prompt, wake the engine, stream the answer back.

use crate::quick::{self, Ask};
use crate::settings::{self, FAMILY_PRESETS};
use crate::{db, engine, net, web, AppState};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::time::Instant;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendRequest {
    pub conversation_id: Option<String>,
    pub model_id: String,
    pub text: String,
    /// Sending the same question again after a failure: don't save it twice.
    #[serde(default)]
    pub retry: bool,
    /// Brain vs brain: answer this one question, keep no history, save nothing.
    #[serde(default)]
    pub ephemeral: bool,
    /// The date where the person is, as they'd write it.
    #[serde(default)]
    pub today: String,
    /// Set only by Quick Ask.
    #[serde(skip)]
    pub quick: Option<Ask>,
}

impl SendRequest {
    pub fn quick(text: String, ask: Ask) -> Self {
        SendRequest {
            conversation_id: None,
            model_id: String::new(),
            text,
            retry: false,
            ephemeral: true,
            today: String::new(),
            quick: Some(ask),
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChatEvent {
    Started {
        conversation_id: String,
    },
    /// searching (the web), engine (first-time setup), waking (loading the model), thinking
    Phase {
        phase: String,
        progress: Option<f32>,
    },
    /// What was looked up, before the answer starts.
    Web {
        web: web::Looked,
    },
    Token {
        text: String,
    },
    /// Family mode swapped the answer for a kind one.
    Replace {
        text: String,
    },
    /// Show the "talk to a trusted adult" card.
    Help,
    Done {
        meta: String,
    },
}

const KIND_SWAP: &str = "Let's talk about something else! That's a question for a trusted grown-up. Want to hear a fun fact or a story instead?";

pub async fn send(
    app: AppHandle,
    req: SendRequest,
    ch: Channel<ChatEvent>,
) -> Result<String, String> {
    let state = app.state::<AppState>();
    let text = req.text.trim().to_string();
    if text.is_empty() {
        return Err("Type a message first.".into());
    }
    let family = state.family();
    let mut tune = state.tune();
    if family.enabled && !FAMILY_PRESETS.contains(&tune.preset.as_str()) {
        tune.preset = "friend".into();
    }

    let quick = req.quick.as_ref();
    let stopped = || match quick {
        Some(q) => state.quick.is_over(q.turn),
        None => state.stop.load(Ordering::Relaxed),
    };

    let model = match quick {
        Some(_) => quick::brain(&state).await,
        None => db::model(&state.db(), &req.model_id),
    }
    .ok_or("Pick a brain first.")?;
    if model.status != "ready" {
        return Err(format!("{} is still downloading.", model.name));
    }
    if family.enabled && !model.family {
        return Err(format!("{} isn't allowed in Family mode.", model.name));
    }

    let conv = req
        .conversation_id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let title: String = text.chars().take(48).collect();
    let history = if req.ephemeral {
        quick.map(Ask::messages).unwrap_or_default()
    } else {
        let db = state.db();
        db::ensure_conversation(&db, &conv, &title, &model.id).map_err(|e| e.to_string())?;
        let mut h = db::messages(&db, &conv).map_err(|e| e.to_string())?;
        let again = req.retry
            && h.last()
                .map(|m| m.role == "user" && m.content == text)
                .unwrap_or(false);
        if again {
            h.pop();
        } else {
            db::add_message(&db, &conv, "user", &text, None).map_err(|e| e.to_string())?;
        }
        h
    };
    let _ = ch.send(ChatEvent::Started {
        conversation_id: conv.clone(),
    });

    // Family mode checks the child's message first. Nothing leaves the computer.
    if family.enabled {
        if settings::needs_help(&text) {
            let _ = ch.send(ChatEvent::Help);
            if !req.ephemeral {
                let _ = db::add_message(&state.db(), &conv, "assistant", "", Some("help"));
            }
            return Ok(conv);
        }
        if settings::blocked(&text) {
            let _ = ch.send(ChatEvent::Replace {
                text: KIND_SWAP.into(),
            });
            if !req.ephemeral {
                let _ = db::add_message(
                    &state.db(),
                    &conv,
                    "assistant",
                    KIND_SWAP,
                    Some("Family mode"),
                );
            }
            return Ok(conv);
        }
    }

    // Look it up first, if they turned web search on. Only the question goes out.
    let search = web::setup(&state.db()).on
        && !req.ephemeral
        && !family.enabled
        && !net::OFFLINE.load(Ordering::Relaxed)
        && !web::small_talk(&text);
    let mut looked = None;
    let mut hits = vec![];
    if search {
        let _ = ch.send(ChatEvent::Phase {
            phase: "searching".into(),
            progress: None,
        });
        state.stop.store(false, Ordering::Relaxed);
        let setup = web::start(&state.db());
        let before = history.iter().rev().find(|m| m.role == "user");
        let q = web::query(&text, before.map(|m| m.content.as_str()));
        let stop = async {
            while !stopped() {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        };
        tokio::select! {
            (l, h) = web::look(&state.http, &setup, &q) => {
                looked = Some(l);
                hits = h;
            }
            _ = stop => return Ok(conv),
        }
    }

    // First chat ever: fetch the engine.
    let hw = state.run_hw();
    let eco = state.eco();
    let bin = match engine::installed(&state.data) {
        Some(b) => b,
        None => {
            let _ = ch.send(ChatEvent::Phase {
                phase: "engine".into(),
                progress: Some(0.0),
            });
            // Someone else (a warm-up) may already be fetching it: show that progress too.
            let ch2 = ch.clone();
            let shared = app.clone();
            let ticker = tokio::spawn(async move {
                let st = shared.state::<AppState>();
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                    let p =
                        st.engine_pct.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0;
                    let _ = ch2.send(ChatEvent::Phase {
                        phase: "engine".into(),
                        progress: Some(p),
                    });
                }
            });
            let got = crate::get_engine(&state, |_| {}).await;
            ticker.abort();
            got?
        }
    };

    // Each brain gets the settings its makers recommend.
    let best = crate::catalog::best_for(model.catalog_id.as_deref(), &model.repo);
    let mut p = tune.params_for(best.as_ref());
    if let Some(q) = quick {
        p.max_tokens = q.max_tokens(&text);
        if let Some((temperature, repeat_penalty)) = q.steady() {
            p.temperature = temperature;
            p.repeat_penalty = repeat_penalty;
        }
    }
    if let Some(q) = quick {
        // Say so now, rather than after loading a brain that can't fit it.
        let most = crate::catalog::safe_ctx(model.size, model.params, u32::MAX, &hw);
        if most < q.needs(&text) {
            return Err("That's a lot of text. Try a shorter piece.".into());
        }
    }
    let mut eng = state.engine.lock().await;
    if stopped() && quick.is_some() {
        return Ok(conv);
    }
    let awake = eng.awake() == model.id;
    if !awake {
        let _ = ch.send(ChatEvent::Phase {
            phase: "waking".into(),
            progress: None,
        });
    }
    let port = match quick {
        // Awake with room to spare: use it exactly as it is, no reload.
        Some(q) if awake && eng.ctx >= q.needs(&text) => eng.port,
        Some(q) => {
            let ctx = quick::ctx_for(q.needs(&text));
            eng.ensure(&bin, &model, ctx, &hw, &state.local).await?
        }
        None => eng.ensure(&bin, &model, p.ctx, &hw, &state.local).await?,
    };
    // Only Quick Ask woke this brain, so it can rest again soon.
    eng.brief = quick.is_some() && (!awake || eng.brief);
    eng.last_used = Some(Instant::now());
    state.guard_tripped.store(false, Ordering::Relaxed);
    state.set_engine_pid(eng.pid());
    // The engine may run with less chat memory than asked, to protect the computer.
    let ctx = eng.ctx;
    // Eco mode keeps answers shorter so the processor rests sooner.
    let max_tokens = p
        .max_tokens
        .min(ctx / 2)
        .min(match quick.map(|q| q.task) {
            // Cutting a rewrite short would lose the end of the text.
            Some(quick::Task::Rewrite | quick::Task::Fix) => u32::MAX,
            _ if eco => 400,
            _ => u32::MAX,
        });
    // Roughly 3 characters a token; keep room for the reply and the instructions.
    let mut room = ctx.saturating_sub(max_tokens + 400) as usize * 3;
    // Quick Ask doesn't change which brain the chat opens with.
    if quick.is_none() {
        db::touch_model(&state.db(), &model.id);
    }
    let _ = ch.send(ChatEvent::Phase {
        phase: "thinking".into(),
        progress: None,
    });

    // The prompt: who to be, how long to answer, then the conversation.
    let mut system = settings::preset_prompt(&tune.preset).to_string();
    let line = tune.length_line();
    if let Some(q) = quick {
        system = q.system().into();
    } else if !line.is_empty() {
        system = format!("{system} {line}");
    }
    if family.enabled {
        system = format!("{}\n\n{system}", family.system_prompt());
    }
    // What they taught it: a note, memories, and matching bits of their files.
    // Not in Quick Ask, where it would only slow a tiny brain down.
    let about = if quick.is_some() {
        Default::default()
    } else {
        crate::teach::about(&state.db())
    };
    let personal = crate::teach::prompt(&about);
    if !personal.is_empty() {
        system = format!("{system}\n\n{personal}");
    }
    // Up to half the chat memory for the web. A question it can't fit beside
    // is answered from memory.
    let mut asked = quick.map_or(text.clone(), |q| q.prompt(&text));
    if let Some(l) = looked.as_mut() {
        let free = room.saturating_sub(system.len() + text.len() + 400);
        let most = (free / 2).min(if eco { 2000 } else { usize::MAX });
        if !hits.is_empty() && most >= 300 {
            (asked, l.sources) = web::prompt(&text, &req.today, &hits, most, model.params < 2.0);
            room = room.saturating_sub(asked.len() - text.len());
        } else if !hits.is_empty() {
            l.note = Some("No room for web results. Try a shorter message, or more Memory in Tune.".into());
        }
        let _ = ch.send(ChatEvent::Web { web: l.clone() });
    }
    let mut sources: Vec<String> = vec![];
    if about.use_files {
        // At most about a third of the chat memory, so answers stay quick.
        let hits = crate::teach::search(&state.db(), &text, room / 3);
        if !hits.is_empty() {
            let mut notes = String::from(
                "Excerpts from the person's own files. Use them when they help, and say which file you used:\n",
            );
            for (name, t) in &hits {
                notes.push_str(&format!("\n[{name}]\n{t}\n"));
                if !sources.contains(name) {
                    sources.push(name.clone());
                }
            }
            system = format!("{system}\n\n{notes}");
        }
    }
    room = room.saturating_sub(system.len() + quick.map_or(text.len(), |_| asked.len()));
    let mut messages = vec![json!({"role": "system", "content": system})];
    let recent: Vec<_> = history
        .into_iter()
        .filter(|m| !m.content.is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .take(24)
        .take_while(|m| {
            let n = m.content.len();
            let fits = n <= room;
            room = room.saturating_sub(n);
            fits
        })
        .collect();
    for m in recent.into_iter().rev() {
        messages.push(json!({"role": m.role, "content": m.content}));
    }
    messages.push(json!({"role": "user", "content": asked}));

    let body = json!({
        "messages": messages,
        "stream": true,
        "temperature": p.temperature,
        "top_p": p.top_p,
        "min_p": p.min_p,
        "top_k": p.top_k,
        "max_tokens": max_tokens,
        "repeat_penalty": p.repeat_penalty,
        "cache_prompt": true,
        "chat_template_kwargs": {"enable_thinking": false},
    });

    if quick.is_none() {
        state.stop.store(false, Ordering::Relaxed);
    }
    let resp = state
        .local
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .json(&body)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| guard_or(&state, &model.name))?;

    let started = Instant::now();
    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut think = ThinkFilter::default();
    let (mut full, mut pending) = (String::new(), String::new());
    let mut tokens_per_sec: Option<f64> = None;
    let mut tokens = 0u32;
    let mut swapped = false;

    'outer: while let Some(chunk) = stream.next().await {
        if stopped() {
            break;
        }
        let Ok(chunk) = chunk else { break };
        buf.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(nl) = buf.find('\n') {
            let line: String = buf.drain(..=nl).collect();
            let Some(data) = line.trim().strip_prefix("data:") else {
                continue;
            };
            let data = data.trim();
            if data == "[DONE]" {
                break 'outer;
            }
            let Ok(v) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            if let Some(t) = v
                .pointer("/timings/predicted_per_second")
                .and_then(Value::as_f64)
            {
                tokens_per_sec = Some(t);
            }
            let piece = v
                .pointer("/choices/0/delta/content")
                .and_then(Value::as_str)
                .unwrap_or("");
            if piece.is_empty() {
                continue;
            }
            tokens += 1;
            let clean = think.push(piece);
            if clean.is_empty() {
                continue;
            }
            full.push_str(&clean);
            if family.enabled {
                // Release whole sentences only after a check.
                pending.push_str(&clean);
                if let Some(cut) = pending.rfind(['.', '!', '?', '\n']) {
                    let ready: String = pending.drain(..=cut).collect();
                    if settings::blocked(&full) {
                        swapped = true;
                        break 'outer;
                    }
                    let _ = ch.send(ChatEvent::Token { text: ready });
                }
            } else {
                let _ = ch.send(ChatEvent::Token { text: clean });
            }
        }
    }
    // The answer may end in something held back, such as "1 <".
    let tail = think.finish();
    full.push_str(&tail);
    pending.push_str(&tail);
    if state.guard_tripped.swap(false, Ordering::Relaxed) {
        eng.stop().await;
        drop(eng);
        if !full.trim().is_empty() && !req.ephemeral {
            let _ = db::add_message_with(
                &state.db(),
                &conv,
                "assistant",
                full.trim(),
                None,
                looked.as_ref(),
            );
        }
        return Err(guard_or(&state, &model.name));
    }
    eng.last_used = Some(Instant::now());
    drop(eng);

    if family.enabled && (swapped || settings::blocked(&full)) {
        full = KIND_SWAP.into();
        let _ = ch.send(ChatEvent::Replace { text: full.clone() });
    } else if !pending.is_empty() {
        let _ = ch.send(ChatEvent::Token { text: pending });
    }

    let tps =
        tokens_per_sec.unwrap_or_else(|| tokens as f64 / started.elapsed().as_secs_f64().max(0.1));
    let place = if hw.backend == "cpu" {
        "on your processor"
    } else {
        "on your graphics chip"
    };
    let mut meta = format!("{} words/s · {}", (tps * 0.75).round() as u32, place);
    if !sources.is_empty() {
        meta = format!("{meta} · from {}", sources.join(", "));
    }
    if !req.ephemeral {
        let _ = db::add_message_with(
            &state.db(),
            &conv,
            "assistant",
            full.trim(),
            Some(&meta),
            looked.as_ref(),
        );
    }
    let _ = ch.send(ChatEvent::Done { meta });
    Ok(conv)
}

/// Hides <think>…</think> blocks some models write before answering.
#[derive(Default)]
pub struct ThinkFilter {
    inside: bool,
    hold: String,
}

impl ThinkFilter {
    /// Call when the answer ends: gives back text held in case it was a tag.
    pub fn finish(&mut self) -> String {
        let held = std::mem::take(&mut self.hold);
        if self.inside {
            String::new()
        } else {
            held
        }
    }

    pub fn push(&mut self, s: &str) -> String {
        self.hold.push_str(s);
        let mut out = String::new();
        loop {
            if self.inside {
                match self.hold.find("</think>") {
                    Some(i) => {
                        self.hold.drain(..i + 8);
                        self.inside = false;
                        self.hold = self.hold.trim_start().to_string();
                    }
                    None => {
                        // Keep only a possible partial end tag.
                        let keep = self.hold.len().saturating_sub(8);
                        let keep = (keep..=self.hold.len())
                            .find(|i| self.hold.is_char_boundary(*i))
                            .unwrap_or(0);
                        self.hold.drain(..keep);
                        return out;
                    }
                }
            } else {
                match self.hold.find("<think>") {
                    Some(i) => {
                        out.push_str(&self.hold[..i]);
                        self.hold.drain(..i + 7);
                        self.inside = true;
                    }
                    None => {
                        // Hold back a tail that could be the start of "<think>".
                        let cut = self
                            .hold
                            .rfind('<')
                            .filter(|i| "<think>".starts_with(&self.hold[*i..]));
                        match cut {
                            Some(i) => {
                                out.push_str(&self.hold[..i]);
                                self.hold.drain(..i);
                            }
                            None => {
                                out.push_str(&self.hold);
                                self.hold.clear();
                            }
                        }
                        return out;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ThinkFilter;

    #[test]
    fn hides_thinking() {
        let mut f = ThinkFilter::default();
        let mut out = String::new();
        for p in [
            "<th",
            "ink>hmm let me",
            " see</thi",
            "nk>\n\nHello",
            " <b>there</b>",
        ] {
            out.push_str(&f.push(p));
        }
        assert_eq!(out, "Hello <b>there</b>");
    }

    fn run(pieces: &[&str]) -> String {
        let mut f = ThinkFilter::default();
        let mut out: String = pieces.iter().map(|p| f.push(p)).collect();
        out.push_str(&f.finish());
        assert_eq!(f.finish(), "", "nothing is given back twice");
        out
    }

    #[test]
    fn keeps_an_ending_that_looks_like_a_tag() {
        assert_eq!(run(&["Bitwise: 1 <"]), "Bitwise: 1 <");
        assert_eq!(run(&["Bitwise: 1 ", "<"]), "Bitwise: 1 <");
        assert_eq!(run(&["The tag is <th", "ink"]), "The tag is <think");
        assert_eq!(run(&["Plain answer."]), "Plain answer.");
        // Unfinished thinking stays hidden.
        assert_eq!(run(&["Hi <think>secret </thi"]), "Hi ");
        assert_eq!(run(&["<think>secret</think>1 <"]), "1 <");
    }
}

fn guard_message(name: &str) -> String {
    format!("Paused {name} to keep your computer smooth: memory was running low. Close a few apps or pick a smaller brain, then try again.")
}

fn guard_or(state: &AppState, name: &str) -> String {
    if state.guard_tripped.swap(false, Ordering::Relaxed) {
        guard_message(name)
    } else {
        format!("{name} stopped unexpectedly. Try again, or pick a smaller brain.")
    }
}
