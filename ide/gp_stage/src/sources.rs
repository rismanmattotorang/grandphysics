//! The question field of the stage. It finds what the library says about a question, and what to open after a scene.
//! Everything it shows was read from a file, and a click leads to the line.

use editor::{Editor, EditorEvent};
use gp_know::{Kind, Knowledge, Passage, Query, Step};
use gp_mcp::Library;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, Render, Task, Window, div,
};
use std::sync::Arc;
use ui::{Tooltip, prelude::*};

/// Something of the graph that the learner wants to see.
pub enum Go {
    Scene(String),
    Declaration(String),
    /// A file of the library and a line in it.
    File(String, u32),
    Address(String),
}

pub struct Sources {
    field: Entity<Editor>,
    /// `None` while the library loads.
    knowledge: Option<Arc<Knowledge>>,
    scene: Option<String>,
    /// The question that `found` answers, without spaces around it.
    asked: String,
    found: Vec<Passage>,
    next: Vec<Step>,
    /// Replaced on every key, so that only the last question is answered.
    _search: Task<()>,
    _load: Task<()>,
    _field: gpui::Subscription,
}

impl EventEmitter<Go> for Sources {}

impl Focusable for Sources {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Sources {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let mut field = Editor::single_line(window, cx);
            field.set_placeholder_text("Ask the library", window, cx);
            field
        });
        let _field = cx.subscribe(&field, |this, _, event, cx| {
            if matches!(event, EditorEvent::BufferEdited) {
                this.search(cx);
            }
        });
        Self {
            field,
            knowledge: None,
            scene: None,
            asked: String::new(),
            found: vec![],
            next: vec![],
            _search: Task::ready(()),
            _load: Task::ready(()),
            _field,
        }
    }

    /// Builds the graph over the library that the stage has read.
    pub fn load(&mut self, library: Arc<Library>, cx: &mut Context<Self>) {
        let work = cx.background_spawn(async move { Arc::new(Knowledge::new(library)) });
        self._load = cx.spawn(async move |this, cx| {
            let knowledge = work.await;
            this.update(cx, |this, cx| {
                this.knowledge = Some(knowledge);
                this.follow(cx);
            })
            .ok();
        });
    }

    /// The learner opened another scene, or a file of their own.
    pub fn set_scene(&mut self, scene: Option<String>, cx: &mut Context<Self>) {
        if self.scene != scene {
            self.scene = scene;
            self.follow(cx);
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        self.next = match (&self.knowledge, &self.scene) {
            (Some(k), Some(scene)) => k.next(scene, 6),
            _ => vec![],
        };
        self.search(cx);
        cx.notify();
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text("", window, cx));
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text(cx).trim().to_owned();
        let (Some(knowledge), false) = (self.knowledge.clone(), text.is_empty()) else {
            self._search = Task::ready(());
            self.found.clear();
            self.asked = text;
            return cx.notify();
        };
        let scene = self.scene.clone();
        let work = cx.background_spawn(async move {
            let query = Query { text: &text, scene: scene.as_deref(), limit: 6, max_chars: 2400 };
            let found = knowledge.search(&query);
            (text, found)
        });
        self._search = cx.spawn(async move |this, cx| {
            let (text, found) = work.await;
            this.update(cx, |this, cx| {
                (this.asked, this.found) = (text, found);
                cx.notify();
            })
            .ok();
        });
    }

    fn open_first(&mut self, _: &menu::Confirm, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(go) = self.found.first().and_then(place) {
            cx.emit(go);
        }
    }

    fn cancel(&mut self, _: &menu::Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
    }

    /// What to open after this scene. The stage shows it below the theorems that the scene cites.
    pub fn render_next(this: &Entity<Self>, cx: &App) -> Option<AnyElement> {
        let next = &this.read(cx).next;
        if next.is_empty() {
            return None;
        }
        let rows = next.iter().enumerate().map(|(i, step)| {
            let (sources, go) = (this.downgrade(), step.clone());
            row(("next", i), step.kind.name(), &step.title, &step.why, &step.title, cx, move |_, _, cx| {
                sources.update(cx, |_, cx| cx.emit(from_id(&go.id))).ok();
            })
        });
        let heading = Label::new("Go on from here").size(LabelSize::XSmall).color(Color::Muted);
        Some(v_flex().gap_1p5().child(div().pt_2().child(heading)).children(rows).into_any_element())
    }
}

/// Where a passage stands.
fn place(p: &Passage) -> Option<Go> {
    Some(match p.id.split_once(':')? {
        ("doc", _) => Go::File(p.source.clone(), p.line.unwrap_or(1)),
        ("concept", _) => Go::Address(p.source.clone()),
        _ => from_id(&p.id),
    })
}

/// The steps after a scene are scenes and declarations only.
fn from_id(id: &str) -> Go {
    match id.split_once(':') {
        Some(("scene", id)) => Go::Scene(id.to_owned()),
        Some((_, name)) => Go::Declaration(name.to_owned()),
        None => Go::Declaration(id.to_owned()),
    }
}

/// The name of a declaration without its namespace, which the tooltip shows in full.
fn short(kind: &str, title: &str) -> String {
    let last = if kind == Kind::Declaration.name() { title.rsplit('.').next() } else { None };
    last.unwrap_or(title).to_owned()
}

fn row(
    id: impl Into<gpui::ElementId>,
    kind: &str,
    title: &str,
    note: &str,
    detail: &str,
    cx: &App,
    open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let (code, word) = match kind {
        "declaration" => (true, "Lean"),
        "doc" => (false, "notes"),
        other => (false, other),
    };
    let name = Label::new(short(kind, title)).size(LabelSize::Small);
    v_flex()
        .id(id.into())
        .p_1p5()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().colors().border_variant)
        .gap_0p5()
        .cursor_pointer()
        .hover(|d| d.bg(cx.theme().colors().element_hover))
        .child(
            h_flex()
                .justify_between()
                .gap_2()
                .child(if code { name.buffer_font(cx).truncate() } else { name.truncate() })
                .child(Label::new(word.to_owned()).size(LabelSize::XSmall).color(Color::Muted)),
        )
        .child(Label::new(note.to_owned()).size(LabelSize::XSmall).color(Color::Muted))
        .tooltip(Tooltip::text(detail.to_owned()))
        .on_click(open)
        .into_any_element()
}

const LONG: usize = 110;

/// The start of the first line, which tells whether the source is the right one.
fn opening(text: &str) -> String {
    let text = text.lines().next().unwrap_or_default().replace('`', "");
    if text.chars().count() <= LONG {
        return text;
    }
    let cut: String = text.chars().take(LONG).collect();
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head))
}

impl Render for Sources {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.field.read(cx).text(cx);
        let typed = !text.trim().is_empty();
        let note = match (&self.knowledge, self.found.is_empty()) {
            (None, _) => Some("Reading the library…"),
            (Some(_), true) if self.asked == text.trim() => Some("The library says nothing about this."),
            _ => None,
        };
        let found = self.found.iter().enumerate().map(|(i, p)| {
            let at = p.line.map_or(p.source.clone(), |line| format!("{}:{line}", p.source));
            let detail = format!("{}\n{at}\nFound because: {}", p.title, p.why);
            let open = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                if let Some(go) = this.found.get(i).and_then(place) {
                    cx.emit(go);
                }
            });
            row(("found", i), &p.kind, &p.title, &opening(&p.text), &detail, cx, open)
        });
        v_flex()
            .gap_1p5()
            .on_action(cx.listener(Self::open_first))
            .on_action(cx.listener(Self::cancel))
            .child(
                h_flex()
                    .px_2()
                    .py_1()
                    .gap_1p5()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().colors().border)
                    .bg(cx.theme().colors().editor_background)
                    .child(Icon::new(IconName::MagnifyingGlass).size(IconSize::Small).color(Color::Muted))
                    .child(div().flex_1().min_w_0().child(self.field.clone()))
                    .when(typed, |d| {
                        d.child(
                            IconButton::new("clear", IconName::Close)
                                .icon_size(IconSize::Small)
                                .tooltip(Tooltip::text("Clear the question"))
                                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx))),
                        )
                    }),
            )
            .when(typed, |d| {
                d.children(note.map(|n| Label::new(n).size(LabelSize::Small).color(Color::Muted))).children(found)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_passage_leads_somewhere() {
        // The scenes and the concepts are there without any Lean library.
        let knowledge = Knowledge::new(Default::default());
        let query = Query { text: "a qubit loses its memory", scene: None, limit: 6, max_chars: 2400 };
        let found = knowledge.search(&query);
        assert!(matches!(place(&found[0]), Some(Go::Scene(id)) if id == "fading-qubit"));
        assert!(found.iter().all(|p| place(p).is_some()));
    }

    #[test]
    fn a_step_after_a_scene_opens_it() {
        let steps = Knowledge::new(Default::default()).next("fading-qubit", 6);
        assert!(!steps.is_empty());
        for step in steps {
            assert!(matches!(from_id(&step.id), Go::Scene(id) if gp_sim::open(&id, &Default::default()).is_some()));
        }
    }

    #[test]
    fn long_texts_end_at_a_word() {
        let text = "word ".repeat(60);
        let cut = opening(&text);
        assert!(cut.ends_with("word…") && cut.chars().count() <= LONG + 1);
    }
}
