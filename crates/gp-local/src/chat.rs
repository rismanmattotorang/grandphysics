//! A conversation, the same for every provider.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    /// The result of a tool call.
    Tool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub text: String,
    /// What the model thought before it answered. Sent back only within the turn that produced it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reasoning: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<ToolCall>,
    /// For [`Role::Tool`]: the call that this answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// The provider's own form of an assistant message. Some providers refuse a
    /// conversation in which it does not come back unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<Value>,
}

impl Message {
    fn of(role: Role, text: impl Into<String>) -> Self {
        Self { role, text: text.into(), reasoning: String::new(), calls: vec![], answers: None, raw: None }
    }
    pub fn system(text: impl Into<String>) -> Self {
        Self::of(Role::System, text)
    }
    pub fn user(text: impl Into<String>) -> Self {
        Self::of(Role::User, text)
    }
    pub fn assistant(text: impl Into<String>) -> Self {
        Self::of(Role::Assistant, text)
    }
    pub fn tool(call: &ToolCall, text: impl Into<String>) -> Self {
        Self { answers: Some(call.id.clone()), ..Self::of(Role::Tool, text) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// A JSON schema.
    pub parameters: Value,
}

/// How long a model may reason before it has to answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Thinking {
    Quick,
    #[default]
    Balanced,
    Deep,
}

#[derive(Clone, Debug, Default)]
pub struct ChatRequest {
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub thinking: Thinking,
    /// Most tokens of reasoning, in place of what `thinking` gives. Only a local model obeys it.
    pub reasoning_limit: Option<usize>,
    /// The limit of the answer, apart from the reasoning.
    pub max_tokens: usize,
}

/// A piece of an answer while it is written.
#[derive(Clone, Debug, PartialEq)]
pub enum Delta {
    /// The model reads the conversation: tokens read, and tokens in all.
    Reading(usize, usize),
    Reasoning(String),
    Text(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Done,
    /// The model wants the results of its tool calls.
    Tools,
    /// The answer reached `max_tokens` or the end of the context.
    Length,
    /// The model wrote the same words over and over, so the engine stopped it.
    Circles,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub input: u64,
    /// Part of `input` that did not have to be read again.
    pub cached: u64,
    pub output: u64,
    /// Seconds spent on reading and on writing, where the engine reports them.
    pub read_s: f64,
    pub write_s: f64,
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub message: Message,
    pub stop: Stop,
    pub usage: Usage,
}

/// Stops a request from another thread.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
