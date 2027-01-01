//! OpenAI. Its current models use tools only through the Responses format.

use crate::chat::{Connection, Emit, own, raw};
use crate::http;
use crate::keys::Secret;
use crate::problem::{Kind, Problem, Result};
use gp_local::{ChatRequest, Delta, Message, Reply, Role, Stop, Thinking, ToolCall, Usage};
use serde_json::{Value, json};

pub(crate) struct Responses {
    url: String,
    key: Secret,
    model: String,
}

impl Responses {
    pub(crate) fn new(url: &str, key: Secret, model: &str) -> Self {
        Self { url: url.into(), key, model: model.into() }
    }

    fn items(&self, m: &Message) -> Vec<Value> {
        if let Some(Value::Array(items)) = own(m, &self.model) {
            return items.clone();
        }
        match m.role {
            Role::System => vec![json!({"role": "developer", "content": m.text})],
            Role::User => vec![json!({"role": "user", "content": m.text})],
            Role::Tool => vec![json!({"type": "function_call_output", "call_id": m.answers, "output": m.text})],
            Role::Assistant => {
                let text = (!m.text.is_empty()).then(|| json!({"role": "assistant", "content": m.text}));
                let calls = m.calls.iter().map(|c| {
                    json!({"type": "function_call", "call_id": c.id, "name": c.name, "arguments": c.args.to_string()})
                });
                text.into_iter().chain(calls).collect()
            }
        }
    }

    fn request(&self, req: &ChatRequest) -> Value {
        let (effort, reasoning) = match req.thinking {
            Thinking::Quick => ("low", 8_000),
            Thinking::Balanced => ("medium", 25_000),
            Thinking::Deep => ("high", 50_000),
        };
        let mut v = json!({
            "model": self.model,
            "input": req.messages.iter().flat_map(|m| self.items(m)).collect::<Vec<_>>(),
            "reasoning": {"effort": effort, "summary": "auto"},
            // Reasoning counts toward the limit, so it gets room of its own.
            "max_output_tokens": req.max_tokens.max(256) + reasoning,
            "store": false,
            "stream": true,
        });
        if !req.tools.is_empty() {
            v["tools"] = req.tools.iter().map(|t| {
                json!({"type": "function", "name": t.name, "description": t.description, "parameters": t.parameters, "strict": false})
            }).collect();
        }
        v
    }
}

impl Connection for Responses {
    fn send(&self, req: &ChatRequest, emit: Emit) -> Result<Reply> {
        let mut m = Message::assistant("");
        let mut done = None;
        http::stream(&format!("{}/responses", self.url), Some(&self.key), &self.request(req), |mut e| {
            let text = e["delta"].as_str().unwrap_or("").to_owned();
            Ok(match e["type"].as_str().unwrap_or("") {
                "response.output_text.delta" => {
                    m.text += &text;
                    emit(Delta::Text(text))
                }
                "response.refusal.delta" => {
                    return Err(Problem::new(Kind::Declined, "The model declined this request."));
                }
                "response.reasoning_summary_text.delta" => {
                    m.reasoning += &text;
                    emit(Delta::Reasoning(text))
                }
                "response.completed" | "response.incomplete" => {
                    done = Some(e["response"].take());
                    false
                }
                "response.failed" => {
                    let e = &e["response"]["error"];
                    let text = format!("{} {}", e["code"].as_str().unwrap_or(""), e["message"].as_str().unwrap_or(""));
                    return Err(Problem::from_status(500, &self.key.redact(text.trim())));
                }
                "error" => {
                    let text = e["message"].as_str().unwrap_or("").to_owned();
                    return Err(Problem::from_status(500, &self.key.redact(&text)));
                }
                _ => true,
            })
        })?;
        let lost = || Problem::new(Kind::Offline, "The connection broke off before the end of the answer.");
        let done = done.ok_or_else(lost)?;
        let output = done["output"].as_array().cloned().unwrap_or_default();
        m.calls = output
            .iter()
            .filter(|i| i["type"] == "function_call")
            .map(|i| {
                let args = i["arguments"].as_str().unwrap_or("{}");
                ToolCall {
                    id: i["call_id"].as_str().unwrap_or("").into(),
                    name: i["name"].as_str().unwrap_or("").into(),
                    args: serde_json::from_str(args).unwrap_or(json!(args)),
                }
            })
            .collect();
        let stop = match done["incomplete_details"]["reason"].as_str() {
            Some("content_filter") => {
                return Err(Problem::new(Kind::Declined, "The provider stopped this answer with its filter."));
            }
            Some(_) => Stop::Length,
            None if !m.calls.is_empty() => Stop::Tools,
            None => Stop::Done,
        };
        m.raw = raw(&self.model, output.into());
        let n = |v: &Value| v.as_u64().unwrap_or(0);
        let u = &done["usage"];
        let usage = Usage {
            input: n(&u["input_tokens"]),
            cached: n(&u["input_tokens_details"]["cached_tokens"]),
            output: n(&u["output_tokens"]),
            ..Default::default()
        };
        Ok(Reply { message: m, stop, usage })
    }
}
