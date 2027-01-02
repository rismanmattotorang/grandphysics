use crate::paint::{self, Palette, number};
use crate::sources::{Go, Sources};
use crate::{AskLibrary, Open, OpenScene, OpenToTheSide, Restart, TogglePlay};
use editor::Editor;
use gp_mcp::Library;
use gp_scene::{Chart, Domain, LawCheck, ParamSpec, Params, Role, SceneSpec, Verdict};
use gp_sim::Scene;
use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, Entity, EventEmitter, FocusHandle, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, Subscription, Task, WeakEntity, Window, canvas, div,
    fill, px, relative,
};
use language::{Buffer, BufferEvent, Point};
use multi_buffer::MultiBuffer;
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc, time::Instant};
use ui::{Divider, Tooltip, prelude::*};
use workspace::{
    OpenOptions, Workspace,
    item::{Item, ItemHandle},
};

const SCENE_SUFFIX: &str = ".gpscene.json";

/// What the stage shows.
#[derive(Clone)]
enum Source {
    BuiltIn(String),
    /// Follows a `.gpscene.json` buffer as it is typed, saved or not.
    File(Entity<Buffer>),
}

struct Loaded {
    spec: SceneSpec,
    scene: Box<dyn Scene>,
    charts: Vec<Chart>,
    checks: Vec<LawCheck>,
}

fn load(id: Option<String>, text: Option<String>, params: &Params) -> Result<Loaded, String> {
    let (spec, scene) = match (id, text) {
        (_, Some(text)) => gp_sim::dsl::open(&text, params)?,
        (Some(id), None) => gp_sim::open(&id, params).ok_or_else(|| format!("no scene named {id:?}"))?,
        (None, None) => return Err("nothing to show".into()),
    };
    let (charts, checks) = (scene.charts(), scene.checks());
    Ok(Loaded { spec, scene, charts, checks })
}

/// Asks the simulator for the answer to the scene's question.
fn judge(id: Option<String>, text: Option<String>) -> Option<Verdict> {
    let source = match (&id, &text) {
        (_, Some(text)) => gp_sim::Source::File(text),
        (Some(id), None) => gp_sim::Source::Id(id),
        (None, None) => return None,
    };
    let challenge = source.open(&Params::new()).ok()?.0.challenge?;
    gp_sim::judge(source, &challenge).ok()
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Param(usize),
    Time,
}

type Track = Rc<Cell<Bounds<Pixels>>>;

/// Below this width the stage stacks its columns.
const WIDE: Pixels = px(920.);

pub struct StageView {
    focus: FocusHandle,
    workspace: WeakEntity<Workspace>,
    catalog: Vec<SceneSpec>,
    source: Source,
    params: Params,
    loaded: Option<Loaded>,
    /// The run that stays on screen while the sliders move.
    kept: Option<Loaded>,
    /// The option the learner picked, and what the simulator says.
    answer: Option<(usize, Verdict)>,
    error: Option<SharedString>,
    library: Arc<Library>,
    sources: Entity<Sources>,
    /// The question field gets the cursor when the stage does.
    asking: bool,
    playing: bool,
    t: f64,
    last_frame: Option<Instant>,
    drag: Option<Drag>,
    tracks: Vec<Track>,
    time_track: Track,
    /// Where the view was last laid out, which decides the layout.
    extent: Track,
    list_open: bool,
    /// Replaced on every change, which cancels the request it supersedes.
    _load: Task<()>,
    _kept: Task<()>,
    _library: Task<()>,
    _buffer: Option<Subscription>,
    _sources: Subscription,
}

impl StageView {
    pub fn register(workspace: &mut Workspace) {
        workspace.register_action(|workspace, _: &Open, window, cx| {
            let pane = workspace.active_pane().clone();
            let source = Self::source_for_active_item(workspace, cx);
            Self::show(workspace, pane, source, true, window, cx);
        });
        workspace.register_action(|workspace, _: &OpenToTheSide, window, cx| {
            let source = Self::source_for_active_item(workspace, cx);
            let origin = workspace.active_pane().clone();
            let pane = workspace.adjacent_pane_of(&origin, window, cx);
            Self::show(workspace, pane, source, false, window, cx);
        });
        workspace.register_action(|workspace, _: &AskLibrary, window, cx| {
            let pane = workspace.active_pane().clone();
            Self::show(workspace, pane, Wanted::Question, true, window, cx);
        });
        workspace.register_action(|workspace, open: &OpenScene, window, cx| {
            let pane = workspace.active_pane().clone();
            Self::show(workspace, pane, Wanted::Scene(open.scene.clone()), false, window, cx);
        });
    }

    /// Whether the editor offers the stage for this file.
    pub fn can_show(item: &dyn ItemHandle, cx: &App) -> bool {
        !matches!(Self::source_for_item(item, cx), Wanted::Anything)
    }

    fn source_for_active_item(workspace: &Workspace, cx: &App) -> Wanted {
        workspace.active_item(cx).map_or(Wanted::Anything, |item| Self::source_for_item(item.as_ref(), cx))
    }

    fn source_for_item(item: &dyn ItemHandle, cx: &App) -> Wanted {
        let Some(buffer) = item.act_as::<MultiBuffer>(cx).and_then(|b| b.read(cx).as_singleton()) else {
            return Wanted::Anything;
        };
        let Some(file) = buffer.read(cx).file() else { return Wanted::Anything };
        let name = file.file_name(cx).to_string();
        if name.ends_with(SCENE_SUFFIX) {
            return Wanted::Buffer(buffer);
        }
        match file.as_local() {
            Some(local) if name.ends_with(".lean") => Wanted::SceneFor(local.abs_path(cx)),
            _ => Wanted::Anything,
        }
    }

    fn show(
        workspace: &mut Workspace,
        pane: Entity<workspace::Pane>,
        wanted: Wanted,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let index = pane.read(cx).items_of_type::<Self>().next();
        let index = index.and_then(|view| Some((pane.read(cx).index_for_item(&view)?, view)));
        if let Some((index, view)) = index {
            view.update(cx, |view, cx| view.want(wanted, cx));
            return pane.update(cx, |pane, cx| pane.activate_item(index, focus, focus, window, cx));
        }
        let handle = workspace.weak_handle();
        let folders: Vec<PathBuf> =
            workspace.project().read(cx).visible_worktrees(cx).map(|w| w.read(cx).abs_path().to_path_buf()).collect();
        let view = cx.new(|cx| Self::new(handle, folders, window, cx));
        view.update(cx, |view, cx| view.want(wanted, cx));
        pane.update(cx, |pane, cx| pane.add_item(Box::new(view), focus, focus, None, window, cx));
    }

    fn new(
        workspace: WeakEntity<Workspace>,
        folders: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let catalog = gp_sim::catalog();
        let first = catalog.first().map(|s| s.id.clone()).unwrap_or_default();
        let index = cx.background_spawn(async move { Library::load(&folders) });
        let library_task = cx.spawn(async move |this, cx| {
            let library = index.await;
            this.update(cx, |this, cx| {
                this.library = Arc::new(library);
                this.sources.update(cx, |sources, cx| sources.load(this.library.clone(), cx));
                cx.notify();
            })
            .ok();
        });
        let sources = cx.new(|cx| Sources::new(window, cx));
        let _sources = cx.subscribe_in(&sources, window, |this, _, go: &Go, window, cx| match go {
            Go::Scene(id) => this.select(Source::BuiltIn(id.clone()), cx),
            Go::Declaration(name) => this.reveal(name, window, cx),
            Go::File(path, line) => this.reveal_file(path, *line, window, cx),
            Go::Address(url) => cx.open_url(url),
        });
        let mut this = Self {
            focus: cx.focus_handle(),
            workspace,
            catalog,
            source: Source::BuiltIn(first),
            params: Params::new(),
            loaded: None,
            kept: None,
            answer: None,
            error: None,
            library: Default::default(),
            sources,
            asking: false,
            playing: true,
            t: 0.0,
            last_frame: None,
            drag: None,
            tracks: vec![],
            time_track: Default::default(),
            extent: Default::default(),
            list_open: false,
            _load: Task::ready(()),
            _kept: Task::ready(()),
            _library: library_task,
            _buffer: None,
            _sources,
        };
        this.tell_assistant();
        cx.on_release(|_, _| gp_agent::acp::OpenScene::tell(&gp_local::store::home(), None)).detach();
        this.follow(cx);
        this.reload(cx);
        this
    }

    /// The assistant then knows what "this" is in a question.
    fn tell_assistant(&self) {
        let open = if let Source::BuiltIn(id) = &self.source { Some(id.as_str()) } else { None };
        gp_agent::acp::OpenScene::tell(&gp_local::store::home(), open);
    }

    fn want(&mut self, wanted: Wanted, cx: &mut Context<Self>) {
        self.asking = matches!(wanted, Wanted::Question);
        match wanted {
            Wanted::Anything | Wanted::Question => {}
            Wanted::Scene(id) => {
                if self.catalog.iter().any(|s| s.id == id) {
                    self.select(Source::BuiltIn(id), cx);
                }
            }
            Wanted::Buffer(buffer) => {
                self._buffer = Some(cx.subscribe(&buffer, |this, _, event: &BufferEvent, cx| {
                    if matches!(event, BufferEvent::Edited { .. } | BufferEvent::Reloaded) {
                        this.reload(cx);
                    }
                }));
                self.select(Source::File(buffer), cx);
            }
            Wanted::SceneFor(path) => {
                // The library may still be loading, so the choice waits for it.
                let library = std::mem::replace(&mut self._library, Task::ready(()));
                self._library = cx.spawn(async move |this, cx| {
                    library.await;
                    this.update(cx, |this, cx| {
                        if let Some(id) = this.library.scene_for(&path) {
                            this.select(Source::BuiltIn(id), cx);
                        }
                    })
                    .ok();
                });
            }
        }
    }

    fn select(&mut self, source: Source, cx: &mut Context<Self>) {
        if matches!(source, Source::BuiltIn(_)) {
            self._buffer = None;
        }
        self.source = source;
        self.tell_assistant();
        self.follow(cx);
        self.list_open = false;
        self.params.clear();
        self.release();
        self.t = 0.0;
        self.reload(cx);
    }

    /// Tells the question field which scene is open.
    fn follow(&self, cx: &mut Context<Self>) {
        let scene = match &self.source {
            Source::BuiltIn(id) => Some(id.clone()),
            Source::File(_) => None,
        };
        self.sources.update(cx, |sources, cx| sources.set_scene(scene, cx));
    }

    fn source(&self, cx: &App) -> (Option<String>, Option<String>) {
        match &self.source {
            Source::BuiltIn(id) => (Some(id.clone()), None),
            Source::File(buffer) => (None, Some(buffer.read(cx).text())),
        }
    }

    fn release(&mut self) {
        self._kept = Task::ready(());
        self.kept = None;
        self.answer = None;
    }

    /// Keeps a run with these settings on screen for comparison.
    fn keep(&mut self, params: Params, cx: &mut Context<Self>) {
        let (id, text) = self.source(cx);
        let work = cx.background_spawn(async move { load(id, text, &params) });
        self._kept = cx.spawn(async move |this, cx| {
            let kept = work.await.ok();
            this.update(cx, |this, cx| {
                this.kept = kept;
                cx.notify();
            })
            .ok();
        });
    }

    /// Runs both settings of the question and shows them over each other.
    fn predict(&mut self, pick: usize, cx: &mut Context<Self>) {
        let Some(c) = self.loaded.as_ref().and_then(|l| l.spec.challenge.clone()) else { return };
        let (id, text) = self.source(cx);
        let work = cx.background_spawn(async move { judge(id, text) });
        self.keep(c.from.clone(), cx);
        self.params = c.from.into_iter().chain(c.to).collect();
        self.t = 0.0;
        self.playing = true;
        let shown = std::mem::replace(&mut self._kept, Task::ready(()));
        self._kept = cx.spawn(async move |this, cx| {
            let verdict = work.await;
            shown.await;
            this.update(cx, |this, cx| {
                this.answer = verdict.map(|v| (pick, v));
                cx.notify();
            })
            .ok();
        });
        self.reload(cx);
    }

    /// Opens the scene off the main thread. Only the newest request can land.
    fn reload(&mut self, cx: &mut Context<Self>) {
        let (id, text) = self.source(cx);
        let params = self.params.clone();
        let work = cx.background_spawn(async move { load(id, text, &params) });
        self._load = cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(loaded) => {
                        this.params = loaded.spec.sanitize(&this.params);
                        this.tracks.resize_with(loaded.spec.params.len(), Default::default);
                        this.loaded = Some(loaded);
                        this.error = None;
                    }
                    // The last good scene stays visible while the file is mid-edit.
                    Err(error) => this.error = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    fn duration(&self) -> f64 {
        self.loaded.as_ref().map_or(1.0, |l| l.spec.duration)
    }

    fn tick(&mut self, window: &mut Window) {
        let now = Instant::now();
        if self.playing && self.loaded.is_some() && self.drag != Some(Drag::Time) {
            if let Some(last) = self.last_frame {
                // A stalled window resumes where it stopped instead of jumping.
                let dt = (now - last).as_secs_f64().min(0.1);
                self.t = (self.t + dt).rem_euclid(self.duration());
            }
            self.last_frame = Some(now);
            window.request_animation_frame();
        } else {
            self.last_frame = None;
        }
    }

    fn drag_to(&mut self, drag: Drag, x: Pixels, cx: &mut Context<Self>) {
        let at = |track: &Track| {
            let b = track.get();
            if b.size.width > px(0.) { f64::from((x - b.left()) / b.size.width).clamp(0.0, 1.0) } else { 0.0 }
        };
        match drag {
            Drag::Time => {
                self.t = at(&self.time_track) * self.duration() * (1.0 - 1e-9);
                cx.notify();
            }
            Drag::Param(i) => {
                let (Some(track), Some(p)) =
                    (self.tracks.get(i), self.loaded.as_ref().and_then(|l| l.spec.params.get(i)))
                else {
                    return;
                };
                let (id, value) = (p.id.clone(), snap(p, p.min + at(track) * (p.max - p.min)));
                self.set_param(id, value, cx);
            }
        }
    }

    fn set_param(&mut self, id: String, value: f64, cx: &mut Context<Self>) {
        if self.params.insert(id, value) != Some(value) {
            self.reload(cx);
        }
    }

    fn reveal(&self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((dir, entry, decl)) = self.library.find(name) else { return };
        self.reveal_at(dir.to_path_buf(), dir.join(&entry.path), decl.line, window, cx);
    }

    /// Opens a file that a library holds at this path.
    fn reveal_file(&self, path: &str, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.library.repos().map(|(dir, _)| (dir.to_path_buf(), dir.join(path))).find(|(_, p)| p.is_file());
        if let Some((dir, path)) = found {
            self.reveal_at(dir, path, line, window, cx);
        }
    }

    fn reveal_at(&self, dir: PathBuf, path: PathBuf, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        let position = Point::new(line.saturating_sub(1), 0);
        let workspace = self.workspace.clone();
        window
            .spawn(cx, async move |cx| {
                // The repository joins the project first, so Lean starts in its root.
                let added = workspace.update(cx, |w, cx| {
                    w.project().clone().update(cx, |p, cx| p.find_or_create_worktree(&dir, true, cx))
                })?;
                added.await?;
                let item = workspace
                    .update_in(cx, |w, window, cx| w.open_abs_path(path, OpenOptions::default(), window, cx))?
                    .await?;
                if let Some(editor) = item.downcast::<Editor>() {
                    editor.update_in(cx, |editor, window, cx| {
                        editor.go_to_singleton_buffer_point(position, window, cx)
                    })?;
                }
                anyhow::Ok(())
            })
            .detach_and_log_err(cx);
    }

    fn render_catalog(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let current = match &self.source {
            Source::BuiltIn(id) => Some(id.clone()),
            Source::File(_) => None,
        };
        let mut list = v_flex().id("scenes").overflow_y_scroll().p_2().gap_0p5();
        list = if wide { list.w(px(188.)).flex_none().h_full() } else { list.size_full() };
        let mut domain = None;
        for (i, spec) in self.catalog.iter().enumerate() {
            if domain != Some(spec.domain) {
                domain = Some(spec.domain);
                list = list.child(
                    div()
                        .px_2()
                        .pt_2()
                        .pb_0p5()
                        .child(Label::new(domain_name(spec.domain)).size(LabelSize::XSmall).color(Color::Muted)),
                );
            }
            let id = spec.id.clone();
            let selected = current.as_ref() == Some(&spec.id);
            list = list.child(
                div()
                    .id(("scene", i))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(selected, |d| d.bg(cx.theme().colors().element_selected))
                    .hover(|d| d.bg(cx.theme().colors().element_hover))
                    .child(Label::new(spec.title.clone()).size(LabelSize::Small))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(Source::BuiltIn(id.clone()), cx))),
            );
        }
        list
    }

    fn render_center(&self, wide: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(loaded) = &self.loaded else {
            let message = self.error.clone().unwrap_or("Opening the scene…".into());
            return div().flex_1().p_4().child(Label::new(message).color(Color::Muted)).into_any_element();
        };
        let frame = loaded.scene.frame(self.t);
        let kept = self.kept.as_ref().map(|k| k.scene.frame(self.t).panels).unwrap_or_default();
        let (panels, cloud, turn) = (frame.panels, frame.cloud, (self.t * 0.25) as f32);
        let charts: Vec<_> = loaded
            .charts
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, c)| {
                let kept = self.kept.as_ref().and_then(|k| k.charts.get(i));
                (c.clone(), kept.cloned(), self.t)
            })
            .collect();
        let has_charts = !charts.is_empty();

        let stage = div().id("stage").flex_grow(3.).flex_basis(relative(0.)).min_h_0().w_full().child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, cx| {
                    let palette = Palette::new(cx);
                    let count = panels.len() + usize::from(!cloud.is_empty());
                    for (i, cell) in cells(bounds, count).enumerate() {
                        match panels.get(i) {
                            Some(p) => paint::panel(p, kept.get(i), cell, &palette, window, cx),
                            None => paint::cloud(&cloud, turn, cell, &palette, window),
                        }
                    }
                },
            )
            .size_full(),
        );
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                v_flex()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .gap_0p5()
                    .child(
                        h_flex()
                            .justify_between()
                            .child(Headline::new(loaded.spec.title.clone()).size(HeadlineSize::Small))
                            .when(!wide, |d| {
                                d.child(Button::new("all-scenes", "All scenes").label_size(LabelSize::Small).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.list_open = true;
                                        cx.notify();
                                    }),
                                ))
                            }),
                    )
                    .child(Label::new(loaded.spec.idea.clone()).color(Color::Muted)),
            )
            .when_some(self.error.clone(), |d, error| {
                d.child(div().px_3().py_1().child(Label::new(error).size(LabelSize::Small).color(Color::Error)))
            })
            .child(stage)
            .when(has_charts, |d| {
                d.child(
                    div().flex_grow(2.).flex_basis(relative(0.)).min_h_0().w_full().child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, cx| {
                                let palette = Palette::new(cx);
                                for ((chart, kept, t), cell) in charts.iter().zip(cells(bounds, charts.len())) {
                                    if let Some(p) = paint::chart_panel(chart, kept.as_ref(), Some(*t)) {
                                        paint::panel(&p, None, cell, &palette, window, cx);
                                    }
                                }
                            },
                        )
                        .size_full(),
                    ),
                )
                .child(self.render_legend(cx))
            })
            .child(self.render_transport(cx))
            .into_any_element()
    }

    fn render_legend(&self, cx: &App) -> impl IntoElement {
        let palette = Palette::new(cx);
        let mut seen = Vec::new();
        for s in self
            .loaded
            .iter()
            .flat_map(|l| l.charts.iter().take(3))
            .filter(|c| c.series.len() > 1)
            .flat_map(|c| &c.series)
        {
            if !seen.iter().any(|(label, _)| *label == s.label) {
                seen.push((s.label.clone(), s.ink));
            }
        }
        h_flex().flex_wrap().px_3().gap_3().children(seen.into_iter().map(move |(label, ink)| {
            h_flex()
                .gap_1()
                .child(div().w_3().h(px(2.)).bg(palette.ink(ink)))
                .child(Label::new(label).size(LabelSize::XSmall).color(Color::Muted))
        }))
    }

    fn render_transport(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (icon, label) = if self.playing { (IconName::DebugPause, "Pause") } else { (IconName::PlayFilled, "Play") };
        h_flex()
            .px_3()
            .py_2()
            .gap_2()
            .child(
                IconButton::new("play", icon)
                    .tooltip(Tooltip::text(label))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle(&TogglePlay, window, cx))),
            )
            .child(
                IconButton::new("restart", IconName::RotateCcw)
                    .tooltip(Tooltip::text("Start again"))
                    .on_click(cx.listener(|this, _, window, cx| this.restart(&Restart, window, cx))),
            )
            .child(div().flex_1().child(self.slider(
                "time",
                Drag::Time,
                self.time_track.clone(),
                self.t / self.duration(),
                cx,
            )))
            .child(
                Button::new("keep", if self.kept.is_some() { "Let the old run go" } else { "Keep this run" })
                    .label_size(LabelSize::Small)
                    .toggle_state(self.kept.is_some())
                    .tooltip(Tooltip::text("Keeps this run in grey while you move a slider"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.kept.is_some() {
                            this.release();
                        } else {
                            this.keep(this.params.clone(), cx);
                        }
                        cx.notify();
                    })),
            )
            .child(
                div().w(px(92.)).child(
                    Label::new(format!("{:.1} / {} s", self.t, number(self.duration())))
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                ),
            )
    }

    fn slider(
        &self,
        id: impl Into<gpui::ElementId>,
        drag: Drag,
        track: Track,
        at: f64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (accent, rail) = (Palette::new(cx).ink(gp_scene::Ink::Primary), cx.theme().colors().border);
        let at = (at as f32).clamp(0., 1.);
        div()
            .id(id.into())
            .h(px(18.))
            .w_full()
            .cursor(CursorStyle::PointingHand)
            .child(
                canvas(
                    {
                        let track = track.clone();
                        move |bounds, _, _| track.set(bounds)
                    },
                    move |b, (), window, _| {
                        let mid = b.center().y;
                        let bar = |w: Pixels| Bounds::new(gpui::point(b.left(), mid - px(1.5)), gpui::size(w, px(3.)));
                        window.paint_quad(fill(bar(b.size.width), rail).corner_radii(px(1.5)));
                        window.paint_quad(fill(bar(b.size.width * at), accent).corner_radii(px(1.5)));
                        let x = b.left() + px(6.) + (b.size.width - px(12.)) * at;
                        let knob = Bounds::new(gpui::point(x - px(6.), mid - px(6.)), gpui::size(px(12.), px(12.)));
                        window.paint_quad(fill(knob, accent).corner_radii(px(6.)));
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.drag = Some(drag);
                    this.drag_to(drag, event.position.x, cx);
                }),
            )
    }

    fn render_param(&self, i: usize, p: &ParamSpec, cx: &mut Context<Self>) -> AnyElement {
        let value = self.params.get(&p.id).copied().unwrap_or(p.default);
        if !p.options.is_empty() {
            return v_flex()
                .gap_1()
                .child(Label::new(p.label.clone()).size(LabelSize::Small))
                .child(h_flex().flex_wrap().gap_1().children(p.options.iter().enumerate().map(|(k, name)| {
                    let id = p.id.clone();
                    Button::new(("option", i * 100 + k), name.clone())
                        .label_size(LabelSize::Small)
                        .toggle_state(value.round() as usize == k)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_param(id.clone(), k as f64, cx)))
                })))
                .into_any_element();
        }
        let track = self.tracks.get(i).cloned().unwrap_or_default();
        v_flex()
            .child(
                h_flex()
                    .justify_between()
                    .child(Label::new(format!("{}  {}", p.label, p.symbol)).size(LabelSize::Small))
                    .child(
                        Label::new(format!("{} {}", number(value), p.unit)).size(LabelSize::Small).color(Color::Muted),
                    ),
            )
            .child(self.slider(("param", i), Drag::Param(i), track, (value - p.min) / (p.max - p.min), cx))
            .into_any_element()
    }

    /// Predict first. The simulator decides which option is right.
    fn render_question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let c = self.loaded.as_ref()?.spec.challenge.as_ref()?;
        let small = |s: String| Label::new(s).size(LabelSize::Small);
        let options = c.options.iter().enumerate().map(|(i, o)| {
            let (mark, color) = match &self.answer {
                Some((_, v)) if v.right == i => ("✓ ", Color::Success),
                Some((pick, _)) if *pick == i => ("Your guess: ", Color::Muted),
                _ => ("", Color::Default),
            };
            Button::new(("guess", i), format!("{mark}{}", o.text))
                .full_width()
                .style(ButtonStyle::Filled)
                .label_size(LabelSize::Small)
                .color(color)
                .disabled(self.answer.is_some())
                .on_click(cx.listener(move |this, _, _, cx| this.predict(i, cx)))
        });
        let card = v_flex()
            .p_2()
            .gap_1()
            .rounded_md()
            .bg(cx.theme().colors().element_background)
            .child(Label::new("Predict first").size(LabelSize::XSmall).color(Color::Accent))
            .child(small(c.ask.clone()))
            .children(options)
            .when_some(self.answer.as_ref(), |d, (_, v)| {
                d.child(small(format!(
                    "{} went from {} to {} {}.",
                    c.reading,
                    number(v.before),
                    number(v.after),
                    v.unit
                )))
                .child(small(c.why.clone()).color(Color::Muted))
            });
        Some(card.into_any_element())
    }

    fn render_side(&self, wide: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(loaded) = &self.loaded else { return div().into_any_element() };
        let sliders: Vec<_> = loaded.spec.params.iter().enumerate().map(|(i, p)| self.render_param(i, p, cx)).collect();
        let question = self.render_question(cx);
        let frame = loaded.scene.frame(self.t);
        let heading = |s: &'static str| div().pt_2().child(Label::new(s).size(LabelSize::XSmall).color(Color::Muted));

        let readouts = frame.readouts.iter().map(|r| {
            h_flex()
                .justify_between()
                .child(Label::new(r.label.clone()).size(LabelSize::Small).color(Color::Muted))
                .child(Label::new(format!("{} {}", number(r.value), r.unit)).size(LabelSize::Small))
        });
        let checks = loaded.checks.iter().enumerate().map(|(i, c)| {
            let (icon, color) =
                if c.holds() { (IconName::Check, Color::Success) } else { (IconName::Warning, Color::Error) };
            let detail = format!(
                "Error {} against a tolerance of {}. {}",
                number(c.residual),
                number(c.tolerance),
                match &c.lean {
                    Some(name) => format!("Proved in Lean as {name}."),
                    None => "Standard physics that the open library does not state yet.".into(),
                }
            );
            h_flex()
                .id(("law", i))
                .gap_1p5()
                .items_start()
                .child(div().pt_0p5().child(Icon::new(icon).size(IconSize::Small).color(color)))
                .child(div().flex_1().min_w_0().child(Label::new(c.law.clone()).size(LabelSize::Small)))
                .when(c.lean.is_some(), |d| d.child(Label::new("Lean").size(LabelSize::XSmall).color(Color::Accent)))
                .tooltip(Tooltip::text(detail))
        });
        let refs = loaded.spec.lean.iter().enumerate().map(|(i, l)| {
            let found = self.library.find(&l.name).map(|(_, _, d)| squash(&d.signature));
            let name = l.name.clone();
            let short = l.name.rsplit('.').next().unwrap_or(&l.name).to_owned();
            let role = match l.role {
                Role::Defines => "defines",
                Role::Checks => "proves",
            };
            v_flex()
                .id(("lean", i))
                .p_1p5()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().colors().border_variant)
                .gap_0p5()
                .child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .child(Label::new(short).size(LabelSize::Small).buffer_font(cx).truncate())
                        .child(Label::new(role).size(LabelSize::XSmall).color(Color::Muted)),
                )
                .child(Label::new(l.note.clone()).size(LabelSize::XSmall).color(Color::Muted))
                .map(|d| match found {
                    Some(signature) => d
                        .cursor_pointer()
                        .hover(|d| d.bg(cx.theme().colors().element_hover))
                        .tooltip(Tooltip::text(format!("{}\n{signature}", l.name)))
                        .on_click(cx.listener(move |this, _, window, cx| this.reveal(&name, window, cx))),
                    None => d.tooltip(Tooltip::text(l.name.clone())),
                })
        });

        v_flex()
            .id("side")
            .map(|d| if wide { d.w(px(272.)).flex_none().h_full() } else { d.w_full().h(relative(0.36)).flex_none() })
            .overflow_y_scroll()
            .p_3()
            .gap_1p5()
            .child(self.sources.clone())
            .children(sliders)
            .child(heading("Now"))
            .children(readouts)
            .children(question)
            .child(Divider::horizontal())
            .child(heading("Laws checked on this run"))
            .children(checks)
            .when(!loaded.spec.explore.is_empty(), |d| {
                d.child(heading("Try this"))
                    .children(loaded.spec.explore.iter().map(|e| Label::new(e.clone()).size(LabelSize::Small)))
            })
            .when(!loaded.spec.lean.is_empty(), |d| {
                d.child(heading(if self.library.is_empty() {
                    "Lean source (clone PhysLib to open it)"
                } else {
                    "Lean source"
                }))
                .children(refs)
            })
            .children(Sources::render_next(&self.sources, cx))
            .into_any_element()
    }

    fn toggle(&mut self, _: &TogglePlay, _: &mut Window, cx: &mut Context<Self>) {
        self.playing = !self.playing;
        cx.notify();
    }

    fn restart(&mut self, _: &Restart, _: &mut Window, cx: &mut Context<Self>) {
        self.t = 0.0;
        cx.notify();
    }
}

enum Wanted {
    Anything,
    /// Whatever is on the stage, with the cursor in the question field.
    Question,
    Buffer(Entity<Buffer>),
    SceneFor(PathBuf),
    /// A built-in scene by its id.
    Scene(String),
}

fn snap(p: &ParamSpec, v: f64) -> f64 {
    (p.min + ((v - p.min) / p.step).round() * p.step).clamp(p.min, p.max)
}

fn squash(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > 400 { s.chars().take(400).chain(['…']).collect() } else { s }
}

/// Splits an area into `n` cells side by side, or stacked when that is roomier.
fn cells(b: Bounds<Pixels>, n: usize) -> impl Iterator<Item = Bounds<Pixels>> {
    let k = n.max(1) as f32;
    let stacked = b.size.width / k < px(240.) && b.size.height / k > px(120.);
    let size =
        if stacked { gpui::size(b.size.width, b.size.height / k) } else { gpui::size(b.size.width / k, b.size.height) };
    (0..n).map(move |i| {
        let i = i as f32;
        let offset = if stacked { gpui::point(px(0.), size.height * i) } else { gpui::point(size.width * i, px(0.)) };
        Bounds::new(b.origin + offset, size)
    })
}

fn domain_name(d: Domain) -> &'static str {
    match d {
        Domain::Mechanics => "Mechanics",
        Domain::Waves => "Waves",
        Domain::Quantum => "Quantum",
        Domain::Thermal => "Thermal",
        Domain::Relativity => "Relativity",
        Domain::CondensedMatter => "Condensed matter",
        Domain::Electromagnetism => "Electromagnetism",
        Domain::Particles => "Particles and fields",
    }
}

impl Render for StageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(window);
        let extent = self.extent.clone();
        // Before the first layout the width is unknown; one more frame settles it.
        let wide = extent.get().size.width == px(0.) || extent.get().size.width >= WIDE;
        let measure = canvas(
            move |bounds, window, _| {
                let crossed = (extent.get().size.width >= WIDE) != (bounds.size.width >= WIDE);
                extent.set(bounds);
                if crossed {
                    window.refresh();
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        div()
            .key_context("GrandPhysicsStage")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::toggle))
            .on_action(cx.listener(Self::restart))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if let Some(drag) = this.drag {
                    if event.pressed_button == Some(MouseButton::Left) {
                        this.drag_to(drag, event.position.x, cx);
                    } else {
                        this.drag = None;
                    }
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.drag = None))
            .relative()
            .flex()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().colors().editor_background)
            .child(measure)
            .map(|d| {
                if wide {
                    d.child(self.render_catalog(true, cx))
                        .child(Divider::vertical())
                        .child(self.render_center(true, cx))
                        .child(Divider::vertical())
                        .child(self.render_side(true, cx))
                } else if self.list_open {
                    d.child(self.render_catalog(false, cx))
                } else {
                    d.flex_col()
                        .child(div().flex_1().min_h_0().w_full().flex().child(self.render_center(false, cx)))
                        .child(Divider::horizontal())
                        .child(self.render_side(false, cx))
                }
            })
    }
}

impl Focusable for StageView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.asking { self.sources.focus_handle(cx) } else { self.focus.clone() }
    }
}

impl EventEmitter<()> for StageView {}

impl Item for StageView {
    type Event = ();

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::PlayOutlined))
    }

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        self.loaded.as_ref().map_or("Stage".into(), |l| l.spec.title.clone().into())
    }

    fn to_item_events(_: &(), _: &mut dyn FnMut(workspace::item::ItemEvent)) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_values_land_on_steps() {
        let (spec, _) = gp_sim::open("harmonic-oscillator", &Params::new()).unwrap();
        for p in &spec.params {
            for v in [p.min, p.default, p.max] {
                assert!((snap(p, v) - v).abs() <= p.step / 2.0 + 1e-12, "{}", p.id);
            }
        }
    }
}
