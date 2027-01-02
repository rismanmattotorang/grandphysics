//! What GrandPhysics adds to Zed: an animation stage, a Lean goals panel, and
//! Lean 4 as a built-in language. Zed itself only calls [`init`] and adds the
//! panel, so the patch against upstream stays small.

mod ai_settings;
mod goals;
mod lean;
mod paint;
mod sources;
mod stage;
mod tools;

pub use ai_settings::AiSettingsView;
pub use goals::GoalsPanel;
pub use stage::StageView;
pub use tools::serve_if_invoked;

use gpui::{Action, App, actions};
use language::LanguageRegistry;
use schemars::JsonSchema;
use serde::Deserialize;
use std::sync::Arc;
use workspace::Workspace;

actions!(
    stage,
    [
        /// Opens the GrandPhysics stage.
        Open,
        /// Opens the stage beside the editor, on the scene that fits the open file.
        OpenToTheSide,
        /// Opens the stage with the cursor in its question field, which finds sources in the library.
        AskLibrary,
        /// Plays or pauses the scene.
        TogglePlay,
        /// Returns the scene to its start.
        Restart,
        /// Shows or hides the Lean goals panel.
        ToggleGoals,
        /// Opens the settings of the AI assistant.
        OpenAiSettings
    ]
);

/// Shows a built-in scene on the stage. Answers of the assistant link to it.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = stage)]
#[serde(deny_unknown_fields)]
pub struct OpenScene {
    pub scene: String,
}

pub fn init(languages: Arc<LanguageRegistry>, cx: &mut App) {
    lean::register(&languages);
    tools::register(cx);
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        AiSettingsView::register(workspace);
        StageView::register(workspace);
        GoalsPanel::register(workspace);
    })
    .detach();
}
