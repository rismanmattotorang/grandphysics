//! One page for the assistant: where it runs, which model, keys, limits and privacy.
//! Every choice is saved at once and holds from the next question on.

use crate::OpenAiSettings;
use gp_ai::keys::{self, Secret, Source};
use gp_ai::settings::Engine;
use gp_ai::{Mode, Provider, Settings, chat, meter};
use gp_local::store::{State, size};
use gp_local::{Cancel, Fit, Machine, ModelSpec, Store, Thinking, catalog};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, PromptLevel, Render, ScrollHandle, Subscription,
    Task, Window, div, px,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use ui::{Callout, Chip, Divider, ProgressBar, Severity, Switch, ToggleState, Tooltip, WithScrollbar, prelude::*};
use ui_input::InputField;
use workspace::{Workspace, item::Item};

/// What is known about a provider's key.
#[derive(Clone, PartialEq)]
enum Key {
    Unknown,
    Missing,
    Saved(SharedString, Source),
}

/// The outcome of a test or an action, shown where the user clicked.
#[derive(Clone)]
enum Note {
    Busy(SharedString),
    Good(SharedString),
    Bad(SharedString),
}

struct Download {
    model: &'static ModelSpec,
    done: Arc<AtomicU64>,
    cancel: Cancel,
    _task: Task<()>,
}

/// Lives as long as the application, so that a download goes on when the page is closed.
pub struct Assistant {
    pub settings: Settings,
    machine: Option<Machine>,
    models: Vec<(&'static ModelSpec, State)>,
    download: Option<Download>,
    download_note: Option<(String, Note)>,
    keys: BTreeMap<Provider, Key>,
    key_note: Option<(Provider, Note)>,
    server_models: Vec<String>,
    server_note: Option<Note>,
    file_note: Option<SharedString>,
    used_today: u64,
    _look: Task<()>,
    _key: Task<()>,
    _server: Task<()>,
}

struct Shared(Entity<Assistant>);
impl Global for Shared {}

/// Where a second copy of the page and the agent panel find the same state.
pub fn assistant(cx: &mut App) -> Entity<Assistant> {
    if let Some(s) = cx.try_global::<Shared>() {
        return s.0.clone();
    }
    let entity = cx.new(Assistant::new);
    cx.set_global(Shared(entity.clone()));
    entity
}

impl Assistant {
    fn new(cx: &mut Context<Self>) -> Self {
        let (settings, note) = Settings::load(&Settings::path());
        let mut this = Self {
            settings,
            machine: None,
            models: vec![],
            download: None,
            download_note: None,
            keys: BTreeMap::new(),
            key_note: None,
            server_models: vec![],
            server_note: None,
            file_note: note.map(Into::into),
            used_today: 0,
            _look: Task::ready(()),
            _key: Task::ready(()),
            _server: Task::ready(()),
        };
        this.look(cx);
        this
    }

    /// Measures the machine, looks for models and asks the keychain, all off the interface thread.
    fn look(&mut self, cx: &mut Context<Self>) {
        self.settings = Settings::load(&Settings::path()).0;
        let machine = self.machine.clone();
        let work = cx.background_spawn(async move {
            let machine = machine.unwrap_or_else(Machine::detect);
            let store = Store::default();
            let models: Vec<_> = catalog::all().iter().map(|m| (m, store.state(m))).collect();
            let keys: BTreeMap<_, _> = Provider::ALL
                .into_iter()
                .map(|p| {
                    let key = match keys::find(p) {
                        Ok(Some((k, source))) => Key::Saved(k.hint().into(), source),
                        _ => Key::Missing,
                    };
                    (p, key)
                })
                .collect();
            (machine, models, keys, meter::today(&meter::path()).tokens)
        });
        self._look = cx.spawn(async move |this, cx| {
            let (machine, models, keys, used) = work.await;
            this.update(cx, |this, cx| {
                this.machine = Some(machine);
                this.models = models;
                this.keys = keys;
                this.used_today = used;
                cx.notify();
            })
            .ok();
        });
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        // The agent panel changes the same file.
        self.settings = Settings::load(&Settings::path()).0;
        change(&mut self.settings);
        self.settings = std::mem::take(&mut self.settings).cleaned();
        self.file_note = self
            .settings
            .save(&Settings::path())
            .err()
            .map(|e| format!("The settings could not be saved to {} ({e}).", Settings::path().display()).into());
        cx.notify();
    }

    fn state(&self, m: &ModelSpec) -> State {
        self.models.iter().find(|(x, _)| x.id == m.id).map_or(State::Missing, |(_, s)| *s)
    }

    /// The local model that answers, the same way that the engine chooses it.
    fn local_model(&self) -> Option<&'static ModelSpec> {
        if let Some(m) = self.settings.local.model.as_deref().and_then(catalog::find) {
            return Some(m).filter(|m| self.state(m) == State::Ready);
        }
        let mut ready: Vec<_> = catalog::for_machine(self.machine.as_ref()?)
            .into_iter()
            .filter(|(m, _)| self.state(m) == State::Ready)
            .collect();
        ready.sort_by_key(|(_, fit)| std::cmp::Reverse(*fit));
        ready.first().map(|(m, _)| *m)
    }

    /// Whether the assistant can answer now, and how to say so.
    pub fn summary(&self) -> (bool, SharedString) {
        let s = &self.settings;
        match (s.mode, s.local.engine) {
            (Mode::Local, Engine::Server) => (
                true,
                format!("Local AI through the server at {}. Nothing leaves this machine.", s.local.server_url).into(),
            ),
            (Mode::Local, Engine::BuiltIn) => match (self.local_model(), &self.machine) {
                (Some(m), _) => (true, format!("Local AI with {}. Nothing leaves this machine.", m.name).into()),
                (None, None) => (true, "Looking at this machine…".into()),
                (None, _) if self.download.is_some() => (false, "Ready as soon as the download is complete.".into()),
                (None, _) => (false, "Download a model to start. After that you need no network.".into()),
            },
            (Mode::Cloud, _) => {
                let (p, info) = (s.cloud.provider, s.cloud.provider.info());
                let name = model_name(p, s.cloud.model(p));
                match self.keys.get(&p) {
                    Some(Key::Missing) => (false, format!("Add a key for {} to start.", info.name).into()),
                    _ => (true, format!("Cloud AI with {name}. Your questions go to {}.", info.maker).into()),
                }
            }
        }
    }

    fn start_download(&mut self, model: &'static ModelSpec, cx: &mut Context<Self>) {
        let (done, cancel) = (Arc::new(AtomicU64::new(0)), Cancel::default());
        let (out, mut result) = futures::channel::oneshot::channel();
        // The download blocks, so it gets a thread and not a place among the background tasks.
        std::thread::spawn({
            let (done, cancel) = (done.clone(), cancel.clone());
            move || {
                let r = Store::default().download(model, &cancel, |n| done.store(n, Ordering::Relaxed));
                out.send(r.map(drop).map_err(|e| format!("{e:#}"))).ok();
            }
        });
        let stopped = cancel.clone();
        let task = cx.spawn(async move |this, cx| {
            let result = loop {
                match result.try_recv() {
                    Ok(Some(r)) => break r,
                    Ok(None) => {}
                    Err(_) => break Err("the download stopped".into()),
                }
                cx.background_executor().timer(Duration::from_millis(200)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            };
            this.update(cx, |this, cx| {
                this.download = None;
                let note = match result {
                    Ok(()) => Some(Note::Good("Downloaded and verified.".into())),
                    Err(_) if stopped.is_cancelled() => None,
                    Err(e) => {
                        Some(Note::Bad(format!("{e}. What is downloaded is kept, so you can go on later.").into()))
                    }
                };
                this.download_note = note.map(|n| (model.id.clone(), n));
                this.look(cx);
                cx.notify();
            })
            .ok();
        });
        self.download_note = None;
        self.download = Some(Download { model, done, cancel, _task: task });
        cx.notify();
    }

    fn remove_model(&mut self, m: &'static ModelSpec, cx: &mut Context<Self>) {
        let note = match Store::default().remove(m) {
            Ok(freed) => Note::Good(format!("Removed. {} are free again.", size(freed)).into()),
            Err(e) => Note::Bad(format!("{e:#}.").into()),
        };
        self.download_note = Some((m.id.clone(), note));
        self.look(cx);
        cx.notify();
    }

    /// Tests a key, and saves it if it is new and works.
    fn try_key(&mut self, p: Provider, new: Option<String>, cx: &mut Context<Self>) {
        let model = self.settings.cloud.model(p).to_owned();
        let work = cx.background_spawn(async move {
            let (key, save) = match new {
                Some(text) => (Secret::new(&text)?, true),
                None => match keys::find(p)? {
                    Some((k, _)) => (k, false),
                    None => return Err(gp_ai::Problem::new(gp_ai::Kind::NoKey, "There is no key yet.")),
                },
            };
            chat::test_key(p, &key, &model)?;
            if save {
                keys::save(p, &key)?;
            }
            Ok(save)
        });
        self.key_note = Some((p, Note::Busy(format!("Asking {}…", p.info().name).into())));
        self._key = cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                let note = match result {
                    Ok(true) => Note::Good("The key works. It is in the keychain of your system.".into()),
                    Ok(false) => Note::Good("The key works.".into()),
                    Err(e) => Note::Bad(e.to_string().into()),
                };
                this.key_note = Some((p, note));
                this.look(cx);
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    fn remove_key(&mut self, p: Provider, cx: &mut Context<Self>) {
        let note = match keys::remove(p) {
            Ok(_) => Note::Good("The key is deleted from the keychain.".into()),
            Err(e) => Note::Bad(e.to_string().into()),
        };
        self.key_note = Some((p, note));
        self.look(cx);
        cx.notify();
    }

    fn find_server(&mut self, url: String, cx: &mut Context<Self>) {
        self.change(cx, |s| s.local.server_url = url.trim().to_owned());
        let work = cx.background_spawn(async move { chat::server_models(url.trim()) });
        self.server_note = Some(Note::Busy("Looking for the server…".into()));
        self._server = cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                (this.server_models, this.server_note) = match result {
                    Ok(m) if m.is_empty() => {
                        (m, Some(Note::Bad("The server answers, but it has no model yet.".into())))
                    }
                    Ok(m) => (m, Some(Note::Good("The server answers.".into()))),
                    Err(e) => (vec![], Some(Note::Bad(format!("{} Is the program running?", e.message).into()))),
                };
                cx.notify();
            })
            .ok();
        });
    }
}

fn model_name<'a>(p: Provider, id: &'a str) -> &'a str {
    p.info().models.iter().find(|m| m.id == id).map_or(id, |m| m.name.as_str())
}

pub struct AiSettingsView {
    focus: FocusHandle,
    scroll: ScrollHandle,
    state: Entity<Assistant>,
    key: Entity<InputField>,
    server: Entity<InputField>,
    /// The model that a second click deletes.
    sure: Option<String>,
    _state: Subscription,
}

impl AiSettingsView {
    pub fn register(workspace: &mut Workspace) {
        workspace.register_action(|workspace, _: &OpenAiSettings, window, cx| Self::open(workspace, window, cx));
    }

    pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        if let Some(view) = workspace.item_of_type::<Self>(cx) {
            workspace.activate_item(&view, true, true, window, cx);
        } else {
            let view = cx.new(|cx| Self::new(window, cx));
            workspace.add_item_to_active_pane(Box::new(view), None, true, window, cx);
        }
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = assistant(cx);
        state.update(cx, |s, cx| s.look(cx));
        let url = state.read(cx).settings.local.server_url.clone();
        let key = cx.new(|cx| InputField::new(window, cx, "Paste the key here").masked(true));
        let server = cx.new(|cx| InputField::new(window, cx, "http://127.0.0.1:11434/v1"));
        server.update(cx, |f, cx| f.set_text(&url, window, cx));
        Self {
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _state: cx.observe(&state, |_, _, cx| cx.notify()),
            state,
            key,
            server,
            sure: None,
        }
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        self.state.update(cx, |s, cx| s.change(cx, change));
    }

    fn section(title: &'static str, about: &'static str) -> Div {
        v_flex().w_full().gap_2().child(
            v_flex()
                .child(Headline::new(title).size(HeadlineSize::XSmall))
                .child(Label::new(about).size(LabelSize::Small).color(Color::Muted)),
        )
    }

    /// Buttons of which one is on, with a line that explains the chosen one.
    fn choice<T: PartialEq + Copy + 'static>(
        &self,
        id: &'static str,
        options: &[(T, &'static str, &'static str)],
        now: T,
        cx: &mut Context<Self>,
        set: impl Fn(&mut Settings, T) + Copy + 'static,
    ) -> Div {
        let about = options.iter().find(|o| o.0 == now).map_or("", |o| o.2);
        v_flex()
            .gap_1()
            .child(h_flex().flex_wrap().gap_1().children(options.iter().enumerate().map(|(i, (value, name, _))| {
                let value = *value;
                Button::new((id, i), *name)
                    .style(ButtonStyle::Outlined)
                    .size(ButtonSize::Medium)
                    .toggle_state(value == now)
                    .selected_style(ButtonStyle::Tinted(ui::TintColor::Accent))
                    .when(value == now, |b| b.start_icon(Icon::new(IconName::Check).size(IconSize::Small)))
                    .tab_index(0isize)
                    .on_click(cx.listener(move |this, _, _, cx| this.change(cx, |s| set(s, value))))
            })))
            .child(Label::new(about).size(LabelSize::Small).color(Color::Muted))
    }

    fn switch(
        &self,
        id: &'static str,
        on: bool,
        title: &'static str,
        about: &'static str,
        cx: &mut Context<Self>,
        set: fn(&mut Settings, bool),
    ) -> impl IntoElement {
        h_flex()
            .w_full()
            .gap_3()
            .justify_between()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(Label::new(title))
                    .child(Label::new(about).size(LabelSize::Small).color(Color::Muted)),
            )
            .child(Switch::new(id, ToggleState::from(on)).tab_index(0isize).aria_label(title).on_click(cx.listener(
                move |this, state: &ToggleState, _, cx| {
                    let on = state.selected();
                    this.change(cx, |s| set(s, on));
                },
            )))
    }

    fn note(note: &Note) -> impl IntoElement {
        let (icon, color, text) = match note {
            Note::Busy(t) => (IconName::ArrowCircle, Color::Muted, t),
            Note::Good(t) => (IconName::Check, Color::Success, t),
            Note::Bad(t) => (IconName::Warning, Color::Error, t),
        };
        h_flex()
            .gap_1p5()
            .items_start()
            .child(div().pt_1().child(Icon::new(icon).size(IconSize::Small).color(color)))
            .child(div().flex_1().min_w_0().child(Label::new(text.clone()).size(LabelSize::Small)))
    }

    /// A choice in a list: a mark, a name, what it is, and actions on the right.
    fn row(
        &self,
        id: impl Into<ElementId>,
        chosen: bool,
        name: impl Into<SharedString>,
        tags: Vec<SharedString>,
        about: impl Into<SharedString>,
        actions: impl IntoElement,
        cx: &App,
    ) -> gpui::Stateful<Div> {
        let colors = cx.theme().colors();
        h_flex()
            .id(id)
            .w_full()
            .p_2()
            .gap_2()
            .items_start()
            .rounded_md()
            .border_1()
            .border_color(if chosen { colors.border_focused } else { colors.border_variant })
            .child(
                h_flex()
                    .mt_1()
                    .size_3p5()
                    .flex_none()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(if chosen { colors.text_accent } else { colors.border })
                    .when(chosen, |d| d.child(div().size_2().rounded_full().bg(colors.text_accent))),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(Label::new(name.into()))
                            .children(tags.into_iter().map(|t| Chip::new(t).label_color(Color::Muted))),
                    )
                    .child(Label::new(about.into()).size(LabelSize::Small).color(Color::Muted)),
            )
            .child(h_flex().flex_none().gap_1().child(actions))
    }

    fn render_model(&self, m: &'static ModelSpec, fit: Fit, default: bool, cx: &mut Context<Self>) -> AnyElement {
        let s = self.state.read(cx);
        let (state, machine) = (s.state(m), s.machine.clone());
        let chosen = s.local_model().is_some_and(|x| x.id == m.id);
        let loading = s.download.as_ref().filter(|d| d.model.id == m.id);
        let busy = s.download.is_some();
        let note = s.download_note.as_ref().filter(|(id, _)| *id == m.id).map(|(_, n)| n.clone());
        let progress = loading.map(|d| d.done.load(Ordering::Relaxed));
        let mut tags: Vec<SharedString> = vec![size(m.bytes).into(), m.license.clone().into()];
        if default {
            tags.insert(0, "Best for this machine".into());
        }
        if let Some(machine) = &machine {
            tags.push(format!("about {:.0} tokens/s", m.speed(machine)).into());
        }
        if fit == Fit::Slow {
            tags.push("Slow here".into());
        }
        let sure = self.sure.as_deref() == Some(&m.id);
        let button = |id: &'static str, text: SharedString| {
            Button::new((id, m.bytes as usize), text).label_size(LabelSize::Small).tab_index(0isize)
        };
        let actions = match (state, progress) {
            (_, Some(_)) => h_flex().child(button("stop", "Stop".into()).on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |s, _| s.download.iter().for_each(|d| d.cancel.cancel()));
            }))),
            (State::Ready, _) => h_flex()
                .gap_1()
                .when(!chosen, |d| {
                    d.child(button("use", "Use".into()).style(ButtonStyle::Filled).on_click(
                        cx.listener(move |this, _, _, cx| this.change(cx, |s| s.local.model = Some(m.id.clone()))),
                    ))
                })
                .child(
                    button("remove", if sure { "Delete the file?".into() } else { "Remove".into() })
                        .when(sure, |b| b.color(Color::Error))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.sure.take().as_deref() == Some(&m.id) {
                                this.state.update(cx, |s, cx| s.remove_model(m, cx));
                            } else {
                                this.sure = Some(m.id.clone());
                            }
                            cx.notify();
                        })),
                ),
            (state, _) => h_flex().child(
                button("get", if matches!(state, State::Partial(_)) { "Continue".into() } else { "Download".into() })
                    .style(if default { ButtonStyle::Tinted(ui::TintColor::Accent) } else { ButtonStyle::Filled })
                    .disabled(busy)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.state.update(cx, |s, cx| s.start_download(m, cx))),
                    ),
            ),
        };
        let about = match (state, progress) {
            (State::Partial(n), None) => format!("{} {} of it is downloaded.", m.about, size(n)),
            _ => m.about.clone(),
        };
        v_flex()
            .w_full()
            .gap_1()
            .child(self.row(("model", m.bytes as usize), chosen, m.name.clone(), tags, about, actions, cx))
            .when_some(progress, |d, n| {
                let checking = n >= m.bytes;
                d.child(ProgressBar::new("progress", n as f32, m.bytes as f32, cx)).child(
                    Label::new(if checking {
                        "Checking the file…".to_owned()
                    } else {
                        format!("{} of {}. You can close this page.", size(n), size(m.bytes))
                    })
                    .size(LabelSize::Small)
                    .color(Color::Muted),
                )
            })
            .when_some(note, |d, n| d.child(Self::note(&n)))
            .into_any_element()
    }

    fn render_local(&self, cx: &mut Context<Self>) -> Div {
        let s = self.state.read(cx);
        let (local, machine) = (s.settings.local.clone(), s.machine.clone());
        let (server_note, server_models) = (s.server_note.clone(), s.server_models.clone());
        let Some(machine) = machine else {
            return Self::section("Model", "Measuring this machine…");
        };
        let fits = catalog::for_machine(&machine);
        let default = catalog::default_for(&machine).map(|m| m.id.as_str());
        let hidden = catalog::all().len() - fits.len();
        let mut body = Self::section(
            "Model",
            "Only models that are strong in mathematics and science, and that fit this machine.",
        )
        .child(Label::new(machine.summary()).size(LabelSize::XSmall).color(Color::Muted));
        if local.engine == Engine::BuiltIn {
            body = body.children(fits.iter().map(|(m, fit)| self.render_model(m, *fit, default == Some(&m.id), cx)));
            if fits.is_empty() {
                body = body.child(Self::note(&Note::Bad(
                    "This machine has too little memory for a local model. Cloud AI works here.".into(),
                )));
            } else if hidden > 0 {
                let more = if hidden == 1 { "1 more model needs".into() } else { format!("{hidden} more models need") };
                body = body.child(
                    Label::new(format!("{more} more memory than this machine has."))
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                );
            }
        }
        body.when(local.engine == Engine::BuiltIn, |d| {
            d.child(self.switch(
                "gpu",
                local.gpu,
                "Let the graphics processor read questions",
                "GrandPhysics times both and keeps the faster one. If the card fails, the processor takes over.",
                cx,
                |s, on| s.local.gpu = on,
            ))
        })
        .child(self.switch(
            "server",
            local.engine == Engine::Server,
            "Use a server on this machine",
            "Start Ollama, LM Studio or llama.cpp with a model, and GrandPhysics uses it.",
            cx,
            |s, on| s.local.engine = if on { Engine::Server } else { Engine::BuiltIn },
        ))
        .when(local.engine == Engine::Server, |d| {
            d.child(h_flex().gap_2().child(div().flex_1().child(self.server.clone())).child(
                Button::new("find-server", "Find models").style(ButtonStyle::Filled).tab_index(0isize).on_click(
                    cx.listener(|this, _, _, cx| {
                        let url = this.server.read(cx).text(cx);
                        this.state.update(cx, |s, cx| s.find_server(url, cx));
                    }),
                ),
            ))
            .when_some(server_note, |d, n| d.child(Self::note(&n)))
            .children(server_models.into_iter().enumerate().map(|(i, name)| {
                let chosen = name == local.server_model;
                let pick = name.clone();
                self.row(("server-model", i), chosen, name, vec![], "", div(), cx).cursor_pointer().on_click(
                    cx.listener(move |this, _, _, cx| this.change(cx, |s| s.local.server_model = pick.clone())),
                )
            }))
        })
    }

    fn render_cloud(&self, cx: &mut Context<Self>) -> Div {
        let s = self.state.read(cx);
        let (now, info) = (s.settings.cloud.provider, s.settings.cloud.provider.info());
        let model = s.settings.cloud.model(now).to_owned();
        let key = s.keys.get(&now).cloned().unwrap_or(Key::Unknown);
        let note = s.key_note.as_ref().filter(|(p, _)| *p == now).map(|(_, n)| n.clone());
        let offline = s.settings.cloud.local_when_offline;
        let busy = matches!(note, Some(Note::Busy(_)));
        let providers: Vec<_> = Provider::ALL.map(|p| (p, p.info().name.as_str(), p.info().note.as_str())).into();

        let key_row = match &key {
            Key::Saved(hint, source) => {
                let place = match source {
                    Source::Keychain => "in the keychain of your system".to_owned(),
                    Source::Environment => format!("from the variable {}", info.key_var),
                };
                h_flex()
                    .gap_2()
                    .child(Icon::new(IconName::Check).size(IconSize::Small).color(Color::Success))
                    .child(div().flex_1().child(Label::new(format!("Key {hint}, {place}"))))
                    .child(Button::new("test-key", "Test").tab_index(0isize).disabled(busy).on_click(
                        cx.listener(move |this, _, _, cx| this.state.update(cx, |s, cx| s.try_key(now, None, cx))),
                    ))
                    .when(*source == Source::Keychain, |d| {
                        d.child(Button::new("delete-key", "Delete").tab_index(0isize).on_click(
                            cx.listener(move |this, _, _, cx| this.state.update(cx, |s, cx| s.remove_key(now, cx))),
                        ))
                    })
            }
            _ => h_flex()
                .gap_2()
                .child(div().flex_1().child(self.key.clone()))
                .child(
                    Button::new("save-key", "Test and save")
                        .style(ButtonStyle::Tinted(ui::TintColor::Accent))
                        .tab_index(0isize)
                        .disabled(busy)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let text = this.key.read(cx).text(cx);
                            // The field is emptied at once, so the key does not stay on the page.
                            this.key.update(cx, |f, cx| f.clear(window, cx));
                            this.state.update(cx, |s, cx| s.try_key(now, Some(text), cx));
                        })),
                )
                .child(
                    Button::new("get-key", "Create a key")
                        .end_icon(Icon::new(IconName::ArrowUpRight).size(IconSize::XSmall))
                        .tab_index(0isize)
                        .tooltip(Tooltip::text(info.key_page.clone()))
                        .on_click(move |_, _, cx| cx.open_url(&now.info().key_page)),
                ),
        };
        v_flex()
            .w_full()
            .gap_5()
            .child(
                Self::section(
                    "Provider",
                    "You pay the provider directly. GrandPhysics takes nothing and sees nothing.",
                )
                .child(self.choice("provider", &providers, now, cx, |s, p| s.cloud.provider = p))
                .child(key_row)
                .when_some(note, |d, n| d.child(Self::note(&n))),
            )
            .child(Self::section("Model", "Only the models that lead in mathematics and science.").children(
                info.models.iter().enumerate().map(|(i, m)| {
                    let tags = if i == 0 { vec!["Recommended".into()] } else { vec![] };
                    let chosen = m.id == model;
                    self.row(("cloud-model", i), chosen, m.name.clone(), tags, m.about.clone(), div(), cx)
                        .cursor_pointer()
                        .hover(|d| d.bg(cx.theme().colors().element_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.change(cx, |s| {
                                s.cloud.models.insert(now, m.id.clone());
                            })
                        }))
                }),
            ))
            .child(self.switch(
                "offline",
                offline,
                "Answer on this machine when the provider cannot be reached",
                "Needs a downloaded local model. The answer says which model wrote it.",
                cx,
                |s, on| s.cloud.local_when_offline = on,
            ))
    }
}

impl EventEmitter<()> for AiSettingsView {}

impl Focusable for AiSettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for AiSettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let (settings, file_note, used) = (s.settings.clone(), s.file_note.clone(), s.used_today);
        let (ready, summary) = s.summary();
        let limit = settings.limits.cloud_tokens_per_day;
        let where_it_runs = [
            (
                Mode::Local,
                "On this machine",
                "Free, private, and it works without a network. Small models make more mistakes, so the assistant checks with the simulator.",
            ),
            (
                Mode::Cloud,
                "In the cloud",
                "Stronger at long and hard questions. It needs your own key, and your questions leave this machine.",
            ),
        ];
        let thinking = [
            (Thinking::Quick, "Quick", "Answers at once. Good for facts."),
            (Thinking::Balanced, "Balanced", "Thinks before it answers. Good for most questions."),
            (Thinking::Deep, "Deep", "Thinks for longer. Good for problems with several steps."),
        ];
        let steps = [
            (4usize, "4 steps", "How often the assistant may run a scene or search the library for one question."),
            (8, "8 steps", "How often the assistant may run a scene or search the library for one question."),
            (20, "20 steps", "For long tasks, such as a proof. A question can take many minutes."),
        ];
        let limits = [
            (0u64, "No limit", "The provider bills what you use."),
            (100_000, "100,000", "Tokens per day, read and written. One question takes about 5,000 to 50,000."),
            (500_000, "500,000", "Tokens per day, read and written. One question takes about 5,000 to 50,000."),
            (2_000_000, "2,000,000", "Tokens per day, read and written. One question takes about 5,000 to 50,000."),
        ];
        let page = v_flex()
            .w_full()
            .max_w(px(720.))
            .mx_auto()
            .p_6()
            .gap_5()
            .child(
                v_flex().gap_1().child(Headline::new("AI assistant").size(HeadlineSize::Medium)).child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            Icon::new(if ready { IconName::Check } else { IconName::Info })
                                .size(IconSize::Small)
                                .color(if ready { Color::Success } else { Color::Accent }),
                        )
                        .child(Label::new(summary)),
                ),
            )
            .when_some(file_note, |d, n| {
                d.child(Callout::new().severity(Severity::Warning).icon(IconName::Warning).title(n))
            })
            .child(
                Self::section("Where it runs", "You can change this at any time, also in the middle of a conversation.")
                    .child(self.choice("mode", &where_it_runs, settings.mode, cx, |s, m| s.mode = m)),
            )
            .child(match settings.mode {
                Mode::Local => self.render_local(cx),
                Mode::Cloud => self.render_cloud(cx),
            })
            .child(Divider::horizontal())
            .child(
                Self::section("Thinking", "More thinking gives better answers and takes longer.")
                    .child(self.choice("thinking", &thinking, settings.thinking, cx, |s, t| s.thinking = t)),
            )
            .child(
                Self::section("Limits", "The assistant stops and tells you when it reaches one.")
                    .child(self.choice("steps", &steps, settings.limits.steps, cx, |s, n| s.limits.steps = n))
                    .when(settings.mode == Mode::Cloud, |d| {
                        d.child(Label::new("Cloud tokens per day")).child(self.choice("daily", &limits, limit, cx, |s, n| s.limits.cloud_tokens_per_day = n)).child(
                            Label::new(format!("{used} tokens used today.")).size(LabelSize::Small).color(Color::Muted),
                        )
                    }),
            )
            .child(
                Self::section("Privacy", "All of this stays on this machine, in files that you can read.")
                    .child(self.switch(
                        "history",
                        settings.privacy.keep_history,
                        "Keep conversations",
                        "So that you can go on with one later.",
                        cx,
                        |s, on| s.privacy.keep_history = on,
                    ))
                    .child(self.switch(
                        "memory",
                        settings.privacy.remember,
                        "Remember my progress",
                        "Which topics you worked on and which predictions were wrong, so that the tutor can come back to them.",
                        cx,
                        |s, on| s.privacy.remember = on,
                    ))
                    .child(h_flex().gap_2().child(
                        Button::new("folder", "Show the files")
                            .style(ButtonStyle::Outlined)
                            .tab_index(0isize)
                            .tooltip(Tooltip::text(gp_local::store::home().display().to_string()))
                            .on_click(|_, _, cx| {
                                let dir = gp_local::store::home();
                                std::fs::create_dir_all(&dir).ok();
                                cx.reveal_path(&dir.join("ai.json"));
                            }),
                    ).child(
                        Button::new("forget", "Delete conversations and memory…")
                            .style(ButtonStyle::Outlined)
                            .tab_index(0isize)
                            .on_click(|_, window, cx| {
                                let sure = window.prompt(
                                    PromptLevel::Warning,
                                    "Delete all conversations and what the assistant remembers about you?",
                                    Some("Models, keys and settings stay. This cannot be undone."),
                                    &["Delete", "Keep"],
                                    cx,
                                );
                                cx.background_spawn(async move {
                                    if sure.await == Ok(0) {
                                        gp_agent::acp::forget_everything(&gp_local::store::home());
                                    }
                                })
                                .detach();
                            }),
                    )),
            );
        div()
            .key_context("AiSettings")
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().colors().editor_background)
            .child(div().id("ai-settings").size_full().overflow_y_scroll().track_scroll(&self.scroll).child(page))
            .vertical_scrollbar_for(&self.scroll, window, cx)
    }
}

impl Item for AiSettingsView {
    type Event = ();

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::Sparkle))
    }

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        "AI assistant".into()
    }

    fn to_item_events(_: &(), _: &mut dyn FnMut(workspace::item::ItemEvent)) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_provider_has_a_named_default() {
        for p in gp_ai::cloud::providers() {
            assert_eq!(model_name(p.id, Settings::default().cloud.model(p.id)), p.models[0].name);
        }
    }
}
