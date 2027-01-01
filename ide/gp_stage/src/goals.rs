use crate::{ToggleGoals, lean::SERVER};
use editor::{Editor, EditorEvent};
use gpui::{
    Action, App, AsyncWindowContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Render,
    Subscription, Task, WeakEntity, Window, px,
};
use language::{PointUtf16, ToPointUtf16};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use ui::prelude::*;
use workspace::{
    Panel, Workspace,
    dock::{DockPosition, PanelEvent},
};

/// Lean's own extension of the language server protocol. Zed extensions cannot
/// send custom requests, which is why this panel is part of the fork.
enum PlainGoal {}

#[derive(Serialize, Deserialize)]
struct PlainGoalReply {
    goals: Vec<String>,
}

impl lsp::request::Request for PlainGoal {
    type Params = lsp::TextDocumentPositionParams;
    type Result = Option<PlainGoalReply>;
    const METHOD: &'static str = "$/lean/plainGoal";
}

enum PlainTermGoal {}

#[derive(Serialize, Deserialize)]
struct PlainTermGoalReply {
    goal: String,
}

impl lsp::request::Request for PlainTermGoal {
    type Params = lsp::TextDocumentPositionParams;
    type Result = Option<PlainTermGoalReply>;
    const METHOD: &'static str = "$/lean/plainTermGoal";
}

enum State {
    /// The cursor is not in a Lean file.
    Idle,
    /// A Lean file is open, but its server is not running yet.
    Starting,
    Goals(Vec<String>),
    Expected(String),
    Nothing,
    Failed(String),
}

pub struct GoalsPanel {
    focus: FocusHandle,
    workspace: WeakEntity<Workspace>,
    position: DockPosition,
    state: State,
    /// Replaced on every cursor move, so only the last position is asked for.
    _request: Task<()>,
    _editor: Option<Subscription>,
    _workspace: Option<Subscription>,
}

impl GoalsPanel {
    pub fn register(workspace: &mut Workspace) {
        workspace.register_action(|workspace, _: &ToggleGoals, window, cx| {
            workspace.toggle_panel_focus::<Self>(window, cx);
        });
    }

    pub async fn load(workspace: WeakEntity<Workspace>, mut cx: AsyncWindowContext) -> anyhow::Result<Entity<Self>> {
        workspace.update_in(&mut cx, |workspace, window, cx| {
            let (handle, this) = (workspace.weak_handle(), cx.entity());
            cx.new(|cx| {
                let watch =
                    cx.subscribe_in(&this, window, |panel: &mut Self, _, event: &workspace::Event, window, cx| {
                        if matches!(event, workspace::Event::ActiveItemChanged) {
                            panel.follow(window, cx);
                        }
                    });
                Self {
                    focus: cx.focus_handle(),
                    workspace: handle,
                    position: DockPosition::Right,
                    state: State::Idle,
                    _request: Task::ready(()),
                    _editor: None,
                    _workspace: Some(watch),
                }
            })
        })
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else { return };
        // Keep the last goals when focus moves to the stage or a terminal.
        let Some(editor) = workspace.read(cx).active_item(cx).and_then(|i| i.act_as::<Editor>(cx)) else { return };
        self._editor = Some(cx.subscribe_in(&editor, window, |this, editor, event: &EditorEvent, window, cx| {
            if matches!(event, EditorEvent::SelectionsChanged { .. } | EditorEvent::BufferEdited) {
                this.ask(editor, window, cx);
            }
        }));
        self.ask(&editor, window, cx);
    }

    fn ask(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let editor = editor.downgrade();
        let workspace = self.workspace.clone();
        self._request = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(80)).await;
            // The server starts after the file opens, so a few retries are normal.
            for wait in [0u64, 500, 1000, 2000, 4000, 8000] {
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                let Ok(target) = cx.update(|_, cx| target(&editor, &workspace, cx)) else { return };
                let state = match target {
                    Target::NotLean => State::Idle,
                    Target::NoServer => State::Starting,
                    Target::Ready(server, at) => query(&server, at).await,
                };
                let retry = matches!(state, State::Starting);
                if this
                    .update(cx, |this, cx| {
                        this.state = state;
                        cx.notify();
                    })
                    .is_err()
                    || !retry
                {
                    return;
                }
            }
        });
    }
}

enum Target {
    NotLean,
    NoServer,
    Ready(std::sync::Arc<lsp::LanguageServer>, lsp::TextDocumentPositionParams),
}

fn target(editor: &WeakEntity<Editor>, workspace: &WeakEntity<Workspace>, cx: &mut App) -> Target {
    let (Some(editor), Some(workspace)) = (editor.upgrade(), workspace.upgrade()) else { return Target::NotLean };
    let head = editor.read(cx).selections.newest_anchor().head();
    let multi = editor.read(cx).buffer().clone();
    let Some((buffer, anchor)) = multi.read(cx).text_anchor_for_position(head, cx) else { return Target::NotLean };
    let (path, position): (_, PointUtf16) = {
        let b = buffer.read(cx);
        if b.language().is_none_or(|l| l.name().as_ref() != "Lean 4") {
            return Target::NotLean;
        }
        let Some(path) = b.file().and_then(|f| f.as_local()).map(|f| f.abs_path(cx)) else { return Target::NotLean };
        (path, anchor.to_point_utf16(&b.snapshot()))
    };
    let Ok(uri) = lsp::Uri::from_file_path(path) else { return Target::NotLean };
    let store = workspace.read(cx).project().read(cx).lsp_store();
    let server = buffer.update(cx, |buffer, cx| {
        store.update(cx, |store, cx| {
            store
                .running_language_servers_for_local_buffer(buffer, cx)
                .find(|(a, _)| a.name() == SERVER)
                .map(|(_, s)| s.clone())
        })
    });
    match server {
        Some(server) => Target::Ready(
            server,
            lsp::TextDocumentPositionParams {
                text_document: lsp::TextDocumentIdentifier { uri },
                position: lsp::Position::new(position.row, position.column),
            },
        ),
        None => Target::NoServer,
    }
}

async fn query(server: &lsp::LanguageServer, at: lsp::TextDocumentPositionParams) -> State {
    // Elaborating a file up to the cursor can take a while on first open.
    let limit = Duration::from_secs(120);
    match server.request::<PlainGoal>(at.clone(), limit).await.into_response() {
        Ok(Some(reply)) => return State::Goals(reply.goals),
        Ok(None) => {}
        Err(error) => return State::Failed(format!("{error:#}")),
    }
    match server.request::<PlainTermGoal>(at, limit).await.into_response() {
        Ok(Some(reply)) => State::Expected(reply.goal),
        Ok(None) => State::Nothing,
        Err(error) => State::Failed(format!("{error:#}")),
    }
}

fn goal_lines(goal: &str, cx: &App) -> impl IntoElement + use<> {
    v_flex().children(goal.lines().map(|line| {
        let color = if line.starts_with('⊢') {
            Color::Accent
        } else if line.starts_with("case ") {
            Color::Muted
        } else {
            Color::Default
        };
        Label::new(line.to_owned()).buffer_font(cx).size(LabelSize::Small).color(color)
    }))
}

impl Render for GoalsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let note = |s: &str| Label::new(s.to_owned()).size(LabelSize::Small).color(Color::Muted);
        let body = v_flex().id("goals").size_full().overflow_y_scroll().p_3().gap_3();
        let body = match &self.state {
            State::Idle => body.child(note("Open a Lean file. The goal at the cursor appears here.")),
            State::Starting => body.child(note("Waiting for the Lean server…")),
            State::Nothing => body.child(note("No goal at the cursor.")),
            State::Failed(error) => body.child(note(error)),
            State::Expected(goal) => body.child(note("Expected type")).child(goal_lines(goal, cx)),
            State::Goals(goals) if goals.is_empty() => body.child(
                h_flex()
                    .gap_1p5()
                    .child(Icon::new(IconName::Check).size(IconSize::Small).color(Color::Success))
                    .child(Label::new("No goals. This step is proved.").size(LabelSize::Small)),
            ),
            State::Goals(goals) => body
                .child(note(&if goals.len() == 1 { "1 goal".into() } else { format!("{} goals", goals.len()) }))
                .children(goals.iter().map(|g| goal_lines(g, cx).into_any_element())),
        };
        v_flex()
            .key_context("LeanGoals")
            .track_focus(&self.focus)
            .size_full()
            .child(div().px_3().pt_2().child(Label::new("Lean goals")))
            .child(body)
    }
}

impl Focusable for GoalsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EventEmitter<PanelEvent> for GoalsPanel {}

impl Panel for GoalsPanel {
    fn persistent_name() -> &'static str {
        "Lean Goals"
    }

    fn panel_key() -> &'static str {
        "LeanGoalsPanel"
    }

    fn position(&self, _: &Window, _: &App) -> DockPosition {
        self.position
    }

    fn position_is_valid(&self, _: DockPosition) -> bool {
        true
    }

    fn set_position(&mut self, position: DockPosition, _: &mut Window, cx: &mut Context<Self>) {
        self.position = position;
        cx.notify();
    }

    fn default_size(&self, _: &Window, _: &App) -> Pixels {
        px(320.)
    }

    fn icon(&self, _: &Window, _: &App) -> Option<IconName> {
        Some(IconName::ListTodo)
    }

    fn icon_tooltip(&self, _: &Window, _: &App) -> Option<&'static str> {
        Some("Lean Goals")
    }

    fn toggle_action(&self) -> Box<dyn Action> {
        Box::new(ToggleGoals)
    }

    fn activation_priority(&self) -> u32 {
        5
    }
}
