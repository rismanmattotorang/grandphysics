//! The chat completions format: OpenRouter, DeepSeek, and servers on this machine.

use crate::chat::{Connection, Emit, own, raw};
use crate::http;
use crate::keys::Secret;
use crate::problem::{Kind, Problem, Result};
use gp_local::{ChatRequest, Delta, Message, Reply, Role, Stop, Thinking, ToolCall, Usage};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    OpenRouter,
    DeepSeek,
    Server,
}

pub(crate) struct Completions {
    url: String,
    key: Option<Secret>,
    model: String,
    style: Style,
}

/// The ids that a provider or a server lists.
pub(crate) fn models(url: &str, key: Option<&Secret>) -> Result<Vec<String>> {
    let list = http::get(&format!("{url}/models"), key)?;
    Ok(list["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()).map(str::to_owned).collect())
}

impl Completions {
    pub(crate) fn new(url: &str, key: Option<Secret>, model: &str, style: Style) -> Self {
        Self { url: url.into(), key, model: model.into(), style }
    }

    fn message(&self, m: &Message) -> Value {
        if let Some(own) = own(m, &self.model) {
            return own.clone();
        }
        match m.role {
            Role::System => json!({"role": "system", "content": m.text}),
            Role::User => json!({"role": "user", "content": m.text}),
            Role::Tool => json!({"role": "tool", "tool_call_id": m.answers, "content": m.text}),
            Role::Assistant => {
                let mut v = json!({"role": "assistant", "content": m.text});
                if !m.calls.is_empty() {
                    v["tool_calls"] = m.calls.iter().map(|c| call(&c.id, &c.name, &c.args.to_string())).collect();
                    // DeepSeek refuses tool calls that come back without the reasoning before them.
                    if self.style == Style::DeepSeek {
                        v["reasoning_content"] = json!(m.reasoning);
                    }
                }
                v
            }
        }
    }

    fn request(&self, req: &ChatRequest) -> Value {
        // Reasoning counts toward the limit here, so it gets room of its own.
        let reasoning = match req.thinking {
            Thinking::Quick => 4_000,
            Thinking::Balanced => 16_000,
            Thinking::Deep => 32_000,
        };
        let mut v = json!({
            "model": self.model,
            "messages": req.messages.iter().map(|m| self.message(m)).collect::<Vec<_>>(),
            "max_tokens": req.max_tokens.max(256) + if self.style == Style::Server { 4_096 } else { reasoning },
            "stream": true,
            "stream_options": {"include_usage": true},
        });
        if !req.tools.is_empty() {
            v["tools"] = req.tools.iter().map(|t| {
                json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.parameters}})
            }).collect();
        }
        let level = |quick, balanced, deep| match req.thinking {
            Thinking::Quick => quick,
            Thinking::Balanced => balanced,
            Thinking::Deep => deep,
        };
        match self.style {
            Style::OpenRouter => v["reasoning"] = json!({"effort": level("low", "medium", "high")}),
            Style::DeepSeek if req.thinking == Thinking::Quick => v["thinking"] = json!({"type": "disabled"}),
            Style::DeepSeek => {
                v["thinking"] = json!({"type": "enabled"});
                v["reasoning_effort"] = json!(level("low", "high", "max"));
            }
            Style::Server => {}
        }
        v
    }
}

fn call(id: &str, name: &str, arguments: &str) -> Value {
    json!({"id": id, "type": "function", "function": {"name": name, "arguments": arguments}})
}

/// Joins the pieces of one reasoning block, which arrive with the same index.
fn add_details(all: &mut Vec<Value>, pieces: &Value) {
    for p in pieces.as_array().into_iter().flatten() {
        let Some(new) = p.as_object() else { continue };
        let same = |a: &&mut Value| !p["index"].is_null() && a["index"] == p["index"] && a["type"] == p["type"];
        let Some(old) = all.iter_mut().rev().find(same) else {
            all.push(p.clone());
            continue;
        };
        for (k, v) in new.iter().filter(|(_, v)| !v.is_null()) {
            match (k.as_str(), old[k].as_str(), v.as_str()) {
                ("text" | "summary" | "data", Some(a), Some(b)) => old[k] = json!(format!("{a}{b}")),
                _ => old[k] = v.clone(),
            }
        }
    }
}

impl Connection for Completions {
    fn send(&self, req: &ChatRequest, emit: Emit) -> Result<Reply> {
        let mut m = Message::assistant("");
        let mut calls: Vec<(String, String, String)> = vec![];
        let (mut details, mut finish, mut usage) = (vec![], None, Usage::default());
        http::stream(&format!("{}/chat/completions", self.url), self.key.as_ref(), &self.request(req), |e| {
            if !e["error"].is_null() {
                let status = e["error"]["code"].as_u64().unwrap_or(500) as u16;
                return Err(Problem::from_status(status, &http::error_message(&e.to_string())));
            }
            if let Some(n) = e["usage"]["prompt_tokens"].as_u64() {
                usage.input = n;
                usage.output = e["usage"]["completion_tokens"].as_u64().unwrap_or(0);
                usage.cached = e["usage"]["prompt_tokens_details"]["cached_tokens"]
                    .as_u64()
                    .or(e["usage"]["prompt_cache_hit_tokens"].as_u64())
                    .unwrap_or(0);
            }
            let choice = &e["choices"][0];
            if let Some(f) = choice["finish_reason"].as_str() {
                finish = Some(f.to_owned());
            }
            let d = &choice["delta"];
            add_details(&mut details, &d["reasoning_details"]);
            for c in d["tool_calls"].as_array().into_iter().flatten() {
                let mut at = c["index"].as_u64().unwrap_or(calls.len() as u64) as usize;
                // Some local servers give every call the index 0.
                let id = c["id"].as_str().unwrap_or("");
                if !id.is_empty() && calls.get(at).is_some_and(|old| !old.0.is_empty() && old.0 != id) {
                    at = calls.len();
                }
                if at > 64 {
                    return Err(Problem::new(Kind::Other, "The model asked for too many tools at once."));
                }
                calls.resize(calls.len().max(at + 1), Default::default());
                let f = &c["function"];
                if calls[at].0.is_empty() {
                    calls[at].0 = id.to_owned();
                }
                calls[at].1 += f["name"].as_str().unwrap_or("");
                calls[at].2 += f["arguments"].as_str().unwrap_or("");
            }
            let mut go = true;
            if let Some(t) = d["reasoning_content"].as_str().or(d["reasoning"].as_str()).filter(|t| !t.is_empty()) {
                m.reasoning += t;
                go &= emit(Delta::Reasoning(t.into()));
            }
            if let Some(t) = d["content"].as_str().filter(|t| !t.is_empty()) {
                m.text += t;
                go &= emit(Delta::Text(t.into()));
            }
            Ok(go)
        })?;
        for (n, c) in calls.iter_mut().enumerate().filter(|(_, c)| c.0.is_empty()) {
            c.0 = format!("call_{n}");
        }
        let calls: Vec<_> = calls.into_iter().filter(|c| !c.1.is_empty()).collect();
        m.calls = calls
            .iter()
            .map(|(id, name, args)| ToolCall {
                id: id.clone(),
                name: name.clone(),
                // The harness refuses arguments that are no object and tells the model why.
                args: serde_json::from_str(if args.is_empty() { "{}" } else { args }).unwrap_or(json!(args)),
            })
            .collect();
        let stop = match finish.as_deref() {
            Some("length") => Stop::Length,
            Some("content_filter") => {
                return Err(Problem::new(Kind::Declined, "The provider stopped this answer with its filter."));
            }
            _ if !m.calls.is_empty() => Stop::Tools,
            Some(_) => Stop::Done,
            None => return Err(Problem::new(Kind::Offline, "The connection broke off before the end of the answer.")),
        };
        let mut own = json!({"role": "assistant", "content": m.text});
        if !calls.is_empty() {
            own["tool_calls"] = calls.iter().map(|(i, n, a)| call(i, n, if a.is_empty() { "{}" } else { a })).collect();
        }
        match self.style {
            Style::OpenRouter if !details.is_empty() => own["reasoning_details"] = json!(details),
            Style::DeepSeek => own["reasoning_content"] = json!(m.reasoning),
            _ => {}
        }
        m.raw = raw(&self.model, own);
        Ok(Reply { message: m, stop, usage })
    }
}
