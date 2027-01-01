//! Claude, through the official Anthropic library.

use crate::chat::{Connection, Emit, own, raw};
use crate::keys::Secret;
use crate::problem::{Kind, Problem, Result};
use anthropic::types::beta::messages as beta;
use anthropic::{Client, ClientBuilder};
use gp_local::{ChatRequest, Delta, Message, Reply, Role, Stop, Thinking, ToolCall, Usage};
use serde_json::{Value, json};

pub(crate) struct Claude {
    client: Client,
    key: Option<Secret>,
    model: String,
}

impl Claude {
    /// Without a key, the library looks for the sign-in of `ant auth login`.
    pub(crate) fn new(key: Option<Secret>, model: &str, url: &str) -> Result<Self> {
        let b = match &key {
            Some(k) => Client::builder().api_key(k.reveal()).base_url(url),
            None => ClientBuilder::from_env(),
        };
        let client = b.build().map_err(|_| Problem::new(Kind::NoKey, "There is no key for Claude."))?;
        Ok(Self { client, key, model: model.into() })
    }

    fn run<T>(&self, work: impl Future<Output = Result<T>>) -> Result<T> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build();
        rt.map_err(|e| Problem::new(Kind::Other, format!("The request could not start ({e}).")))?.block_on(work)
    }

    fn problem(&self, e: anthropic::Error) -> Problem {
        use anthropic::Error;
        let p = match &e {
            Error::Api(a) => Problem::from_status(a.status().as_u16(), a.message().unwrap_or("")),
            Error::Event(a) => Problem::from_status(500, &a.to_string()),
            Error::Timeout(_) | Error::Connection(_) => {
                Problem::new(Kind::Offline, format!("Claude cannot be reached ({e})."))
            }
            Error::Config(_) => Problem::new(Kind::NoKey, format!("There is no key for Claude ({e}).")),
            _ => Problem::new(Kind::Other, format!("{e}.")),
        };
        match &self.key {
            Some(k) => Problem { message: k.redact(&p.message), ..p },
            None => p,
        }
    }

    /// Costs nothing: it only looks the model up.
    pub(crate) fn test(&self) -> Result<()> {
        self.run(async {
            let found = self.client.models().retrieve(self.model.as_str()).await;
            found.map(|_| ()).map_err(|e| self.problem(e.into()))
        })
    }

    fn params(&self, req: &ChatRequest) -> Result<beta::MessageCreateParams> {
        let (effort, reasoning) = match req.thinking {
            Thinking::Quick => (beta::BetaEffortLevel::Low, 8_000),
            Thinking::Balanced => (beta::BetaEffortLevel::Medium, 16_000),
            Thinking::Deep => (beta::BetaEffortLevel::High, 32_000),
        };
        let system: Vec<_> = req.messages.iter().filter(|m| m.role == Role::System).map(|m| m.text.as_str()).collect();
        let messages = messages(&req.messages, &self.model)
            .into_iter()
            .map(|m| serde_json::from_value(m).map_err(|e| Problem::new(Kind::Other, format!("{e}."))))
            .collect::<Result<Vec<beta::BetaMessageParam>>>()?;
        let show = beta::BetaThinkingConfigAdaptive::new().display(beta::BetaThinkingDisplayMode::Summarized);
        let mut p =
            beta::MessageCreateParams::new(self.model.as_str(), messages, (req.max_tokens.max(256) + reasoning) as i64)
                .system(system.join("\n\n"))
                .thinking(show)
                .output_config(beta::BetaOutputConfig::new().effort(effort))
                .cache_control(beta::BetaCacheControlEphemeral::new())
                // A declined request is retried on the provider's fallback model.
                .add_beta("server-side-fallback-2026-07-01")
                .fallbacks(beta::BetaFallbacksParam::Default);
        for t in &req.tools {
            let schema: beta::BetaToolInputSchema = serde_json::from_value(t.parameters.clone())
                .map_err(|e| Problem::new(Kind::Other, format!("The tool {} has a wrong schema ({e}).", t.name)))?;
            let tool = beta::BetaTool::new(t.name.as_str(), schema).description(t.description.as_str());
            p = p.add_tool(tool.eager_input_streaming(true));
        }
        Ok(p)
    }
}

/// The conversation in the format of the API. Results of tools that ran together share one message.
fn messages(all: &[Message], model: &str) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for (i, m) in all.iter().enumerate() {
        match m.role {
            Role::System => {}
            Role::User => out.push(json!({"role": "user", "content": m.text})),
            Role::Assistant => {
                let content = own(m, model).cloned().unwrap_or_else(|| {
                    let text = (!m.text.trim().is_empty()).then(|| json!({"type": "text", "text": m.text}));
                    let calls = m
                        .calls
                        .iter()
                        .map(|c| json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.args}));
                    text.into_iter().chain(calls).collect()
                });
                if content.as_array().is_some_and(|c| !c.is_empty()) {
                    out.push(json!({"role": "assistant", "content": content}));
                }
            }
            Role::Tool => {
                let r = json!({"type": "tool_result", "tool_use_id": m.answers, "content": m.text});
                match out.last_mut().filter(|_| i > 0 && all[i - 1].role == Role::Tool) {
                    Some(last) => last["content"].as_array_mut().expect("made below").push(r),
                    None => out.push(json!({"role": "user", "content": [r]})),
                }
            }
        }
    }
    out
}

impl Connection for Claude {
    fn send(&self, req: &ChatRequest, emit: Emit) -> Result<Reply> {
        let params = self.params(req)?;
        self.run(async {
            let call = self.client.beta().messages().create_stream(params).accumulate();
            let mut stream = call.await.map_err(|e| self.problem(e.into()))?;
            while let Some(event) = stream.try_next().await.map_err(|e| self.problem(e.into()))? {
                let beta::BetaMessageStreamEvent::ContentBlockDelta(d) = event else { continue };
                let go = match d.delta {
                    beta::BetaContentBlockDelta::Text(t) => emit(Delta::Text(t.text)),
                    beta::BetaContentBlockDelta::Thinking(t) => emit(Delta::Reasoning(t.thinking)),
                    _ => true,
                };
                if !go {
                    // Nobody waits for the rest. Dropping the stream ends the request.
                    let (message, usage) = (Message::assistant(""), Usage::default());
                    return Ok(Reply { message, stop: Stop::Cancelled, usage });
                }
            }
            let message = stream.final_message().await.map_err(|e| self.problem(e.into()))?;
            self.reply(message)
        })
    }
}

impl Claude {
    fn reply(&self, message: beta::BetaMessage) -> Result<Reply> {
        let calls: Vec<_> = message
            .tool_uses()
            .map(|t| ToolCall { id: t.id.clone(), name: t.name.clone(), args: json!(t.input) })
            .collect();
        let stop = match message.stop_reason {
            Some(beta::BetaStopReason::Refusal) => {
                return Err(Problem::new(Kind::Declined, "The model declined this request."));
            }
            Some(beta::BetaStopReason::ToolUse) => Stop::Tools,
            Some(beta::BetaStopReason::MaxTokens | beta::BetaStopReason::ModelContextWindowExceeded) => Stop::Length,
            _ => Stop::Done,
        };
        let mut m = Message::assistant(message.text());
        // An answer that was cut off can end in an unfinished call, which must not run.
        m.calls = if stop == Stop::Tools { calls } else { vec![] };
        let mut content = json!(message.content);
        if let Some(blocks) = content.as_array_mut() {
            let thoughts: Vec<_> = blocks.iter().filter_map(|b| b["thinking"].as_str()).collect();
            m.reasoning = thoughts.join("\n\n");
            // The API refuses empty text, and a call without a result.
            blocks.retain(|b| match b["type"].as_str() {
                Some("text") => b["text"].as_str().is_some_and(|t| !t.is_empty()),
                Some("tool_use") => stop == Stop::Tools,
                _ => true,
            });
        }
        m.raw = raw(&self.model, content);
        let (u, n) = (&message.usage, |v: Option<i64>| v.unwrap_or(0) as u64);
        let cached = n(u.cache_read_input_tokens);
        let usage = Usage {
            input: u.input_tokens as u64 + cached + n(u.cache_creation_input_tokens),
            cached,
            output: u.output_tokens as u64,
            ..Default::default()
        };
        Ok(Reply { message: m, stop, usage })
    }
}
