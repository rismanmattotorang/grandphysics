//! The physics assistant: one harness for local and cloud models.
//!
//! `docs/agents.md` explains the design and has the measurements.

pub mod acp;
pub mod agent;
pub mod check;
pub mod eval;
mod math;
pub mod memory;
pub mod tools;

pub use agent::{Agent, Answer, Ask, COMMANDS, Event, Host, Parts};
pub use memory::{Archive, Conversation, Learner};
