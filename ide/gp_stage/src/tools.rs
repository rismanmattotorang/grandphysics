//! Gives the agent panel the physics assistant and the GrandPhysics tools, with nothing to install: the
//! IDE starts a second copy of itself that only serves them.

use anyhow::Result;
use context_server::ContextServerCommand;
use extension::ContextServerConfiguration;
use gpui::{App, AsyncApp, Entity, Task};
use project::context_server_store::registry::{ContextServerDescriptor, ContextServerDescriptorRegistry};
use project::worktree_store::WorktreeStore;
use std::{path::PathBuf, sync::Arc};

const FLAG: &str = "--gp-mcp";
/// The physics assistant. `agent_servers` in the default settings starts it.
const AGENT: &str = "--gp-agent";

struct Tools;

impl ContextServerDescriptor for Tools {
    fn command(&self, worktrees: Entity<WorktreeStore>, cx: &AsyncApp) -> Task<Result<ContextServerCommand>> {
        let root = worktrees.read_with(cx, |store, cx| {
            store.visible_worktrees(cx).next().map(|w| w.read(cx).abs_path().to_string_lossy().into_owned())
        });
        Task::ready(std::env::current_exe().map_err(Into::into).map(|path| ContextServerCommand {
            path,
            args: std::iter::once(FLAG.to_owned()).chain(root).collect(),
            env: None,
            // Long enough for the kernel to check a file that imports PhysLib.
            timeout: Some(300),
        }))
    }

    fn configuration(
        &self,
        _: Entity<WorktreeStore>,
        _: &AsyncApp,
    ) -> Task<Result<Option<ContextServerConfiguration>>> {
        Task::ready(Ok(None))
    }
}

pub fn register(cx: &mut App) {
    ContextServerDescriptorRegistry::default_global(cx).update(cx, |registry, cx| {
        registry.register_context_server_descriptor("grandphysics".into(), Arc::new(Tools), cx);
    });
}

/// Serves the tools or the assistant, and returns true when this process was started for that.
pub fn serve_if_invoked() -> bool {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_ref().is_some_and(|a| a == AGENT) {
        if let Err(error) = gp_agent::acp::run() {
            eprintln!("{error}");
        }
        return true;
    }
    if first.is_none_or(|a| a != FLAG) {
        return false;
    }
    let root = args.next().map_or_else(|| PathBuf::from("."), PathBuf::from);
    let (input, output) = (std::io::stdin().lock(), std::io::stdout().lock());
    if let Err(error) = gp_mcp::serve(&gp_mcp::Tools::new(root), input, output) {
        eprintln!("{error}");
    }
    true
}
