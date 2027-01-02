//! Language models that run on the learner's own machine.
//!
//! - [`machine`] measures what the machine has.
//! - [`catalog`] lists the few models worth running and says which of them fit.
//! - [`store`] downloads, verifies and removes model files.
//! - [`prompt`] turns a conversation into the text a model was trained on, and reads tool calls back.
//! - [`engine`] runs one model on a thread of its own, with Smiley Core from
//!   [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql).
//!
//! Only [`store`] opens a network connection, and only when it is asked to download.

pub mod catalog;
pub mod chat;
pub mod engine;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod machine;
pub mod prompt;
pub mod store;

pub use catalog::{Fit, ModelSpec};
pub use chat::{Cancel, ChatRequest, Delta, Message, Reply, Role, Stop, Thinking, ToolCall, ToolSpec, Usage};
pub use engine::{EngineConfig, LocalEngine};
pub use machine::Machine;
pub use store::Store;
