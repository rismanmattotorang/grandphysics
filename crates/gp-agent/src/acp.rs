//! The assistant as an agent for editors, over the Agent Client Protocol (version 1, JSON lines).
//!
//! The IDE starts a second copy of itself for this. A model that fails or needs much memory
//! then cannot take the editor with it.

use crate::agent::{Agent, Ask, COMMANDS, Event, Host, LOOK};
use crate::memory::{Archive, Conversation, Learner, date};
use crate::tools::clip;
use gp_ai::{Chat, Mode, Problem, Settings};
use gp_local::{Cancel, Store, Thinking, catalog, store::State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Connects to the model that the settings name.
pub type Connect = dyn Fn(&Settings) -> Result<Box<dyn Chat>, Problem> + Send + Sync;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The scene on the learner's stage, which the IDE writes for the assistant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenScene {
    pub scene: String,
}

impl OpenScene {
    fn path(home: &Path) -> PathBuf {
        home.join("open-scene.json")
    }
    /// `None` says that no scene is open.
    pub fn tell(home: &Path, scene: Option<&str>) {
        let path = Self::path(home);
        let _ = match scene {
            Some(s) => {
                std::fs::create_dir_all(home).and_then(|()| std::fs::write(path, json!({"scene": s}).to_string()))
            }
            None => std::fs::remove_file(path),
        };
    }
    fn read(home: &Path) -> Option<Self> {
        serde_json::from_str(&std::fs::read_to_string(Self::path(home)).ok()?).ok()
    }
}

struct Session {
    talk: Conversation,
    cancel: Cancel,
    agent: Arc<Agent>,
}

struct Model {
    settings: Settings,
    chat: Arc<dyn Chat>,
}

pub struct Server<W> {
    out: Mutex<W>,
    home: PathBuf,
    connect: Box<Connect>,
    sessions: Mutex<HashMap<String, Arc<Mutex<Session>>>>,
    /// Apart from the session, so that a stop does not wait for the answer that it stops.
    cancels: Mutex<HashMap<String, Cancel>>,
    agents: Mutex<HashMap<PathBuf, Arc<Agent>>>,
    model: Mutex<Option<Model>>,
    waiting: Mutex<HashMap<u64, Sender<Value>>>,
    next: AtomicU64,
}

struct Window<'a, W: Write> {
    server: &'a Server<W>,
    session: &'a str,
    /// The end of the look in the library. It waits until the model has read what was found,
    /// so that the learner sees something move during the longest silence.
    found: Option<Value>,
    share: usize,
    looks: String,
    /// The tool that runs now. They run one after the other.
    call: String,
    /// A calculation that runs. Its result belongs beside it, not behind a click.
    sum: Option<String>,
    stars: Stars,
}

/// Turns the stars of a formula into dots: an editor reads `2*pi*r` as Markdown and shows "2pir" with a slanted pi.
/// Text comes in pieces, so a star waits for the character after it. Code between backticks stays as it is.
#[derive(Default)]
struct Stars {
    before: Option<char>,
    waits: bool,
    code: bool,
}

impl Stars {
    fn pass(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + 2);
        for c in text.chars() {
            if std::mem::take(&mut self.waits) {
                let times = c.is_alphanumeric() || c == '(';
                out.push(if times { '·' } else { '*' });
                self.before = Some('*');
            }
            self.code ^= c == '`';
            let after = self.before.replace(c);
            if c == '*' && !self.code && after.is_some_and(|p| p.is_alphanumeric() || p == ')') {
                self.waits = true;
            } else {
                out.push(c);
            }
        }
        out
    }
    fn rest(&mut self) -> String {
        if std::mem::take(&mut *self).waits { "*".into() } else { String::new() }
    }
}

impl<W: Write> Window<'_, W> {
    /// Sends the star that still waits for the character after it.
    fn finish_text(&mut self) {
        let rest = self.stars.rest();
        if !rest.is_empty() {
            let content = json!({"type": "text", "text": rest});
            self.server.update(self.session, &json!({"sessionUpdate": "agent_message_chunk", "content": content}));
        }
    }
    fn settle(&mut self) {
        if let Some(u) = self.found.take() {
            self.server.update(self.session, &u);
        }
    }
}

impl<W: Write> Host for Window<'_, W> {
    fn on(&mut self, event: Event) {
        let text = |t: String| json!({"type": "text", "text": t});
        if !matches!(event, Event::Reading(..)) {
            self.settle();
        }
        if !matches!(event, Event::Text(_)) {
            self.finish_text();
        }
        let update = match event {
            Event::Text(t) => {
                json!({"sessionUpdate": "agent_message_chunk", "content": text(self.stars.pass(&t))})
            }
            Event::Thinking(t) => json!({"sessionUpdate": "agent_thought_chunk", "content": text(t)}),
            Event::ToolStarted { id, name, title, args } => {
                let kind = match name.as_str() {
                    "find_knowledge" | "related" | "search_declarations" | "list_scenes" => "search",
                    "read_declaration" | "scene_format" => "read",
                    "save_scene" | "write" => "edit",
                    // The editor shows "execute" as a command in a shell, and this is none.
                    _ => "other",
                };
                self.sum = (name == "calculate").then(|| title.clone());
                // A model counts its calls anew in every turn, and an editor takes an id that it knows for an update.
                self.call = format!("{id}-{}", self.server.next.fetch_add(1, Ordering::Relaxed));
                if id == LOOK {
                    self.looks.clone_from(&self.call);
                }
                json!({"sessionUpdate": "tool_call", "toolCallId": self.call, "title": title, "kind": kind,
                       "status": "in_progress", "rawInput": args})
            }
            Event::ToolEnded { id, ok, text: t, place } => {
                let status = if ok { "completed" } else { "failed" };
                // A list of results stays inside, and its first line says nothing in a title.
                let single = !t.starts_with("- ");
                let t = Stars::default().pass(&t);
                let mut u = json!({"sessionUpdate": "tool_call_update", "toolCallId": self.call, "status": status,
                                   "content": [{"type": "content", "content": text(clip(&t, 6000))}]});
                if let Some((path, line)) = place {
                    u["locations"] = json!([{"path": path, "line": line}]);
                }
                if let Some(title) = self.sum.take().filter(|_| ok && single) {
                    u["title"] = json!(format!("{title} = {t}"));
                }
                if id == LOOK {
                    u["title"] = json!("Looked in the library");
                    self.found = Some(u);
                    return;
                }
                u
            }
            Event::Reading(done, all) => {
                let share = done * 10 / all.max(1) * 10;
                if self.found.is_none() || share == self.share {
                    return;
                }
                self.share = share;
                json!({"sessionUpdate": "tool_call_update", "toolCallId": self.looks,
                       "title": format!("Reading what the library says, {share} %")})
            }
        };
        self.server.update(self.session, &update);
    }

    fn allow(&mut self, what: &str) -> bool {
        let n = self.server.next.fetch_add(1, Ordering::Relaxed);
        let id = format!("allow-{n}");
        let options = json!([{"optionId": "yes", "name": "Save", "kind": "allow_once"},
                             {"optionId": "no", "name": "Do not save", "kind": "reject_once"}]);
        self.server.update(
            self.session,
            &json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": what, "kind": "edit", "status": "pending"}),
        );
        let call = json!({"toolCallId": id, "title": what, "kind": "edit", "status": "pending"});
        let reply = self.server.request(
            "session/request_permission",
            &json!({"sessionId": self.session, "toolCall": call, "options": options}),
        );
        let yes = reply.is_some_and(|r| r["outcome"]["optionId"] == "yes");
        let status = if yes { "completed" } else { "failed" };
        self.server
            .update(self.session, &json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status}));
        yes
    }

    fn links(&self) -> bool {
        true
    }
}

struct Failure(i64, String);

fn bad(message: impl Into<String>) -> Failure {
    Failure(-32602, message.into())
}

impl<W: Write + Send + 'static> Server<W> {
    pub fn new(out: W, home: PathBuf, connect: Box<Connect>) -> Arc<Self> {
        Arc::new(Self {
            out: Mutex::new(out),
            home,
            connect,
            sessions: Mutex::default(),
            cancels: Mutex::default(),
            agents: Mutex::default(),
            model: Mutex::default(),
            waiting: Mutex::default(),
            next: AtomicU64::new(1),
        })
    }

    /// Serves until the input closes.
    pub fn serve(self: &Arc<Self>, input: impl BufRead) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
            let Some(method) = m["method"].as_str() else {
                // An answer to one of our requests.
                if let Some(s) = m["id"].as_u64().and_then(|id| lock(&self.waiting).remove(&id)) {
                    let _ = s.send(m["result"].clone());
                }
                continue;
            };
            let (method, params, id) = (method.to_owned(), m["params"].clone(), m.get("id").cloned());
            if method == "session/cancel" {
                if let Some(c) = params["sessionId"].as_str().and_then(|s| lock(&self.cancels).get(s).cloned()) {
                    c.cancel();
                }
                continue;
            }
            let Some(id) = id else { continue };
            // An answer takes its time, and a stop must get through meanwhile.
            if method == "session/prompt" {
                let server = self.clone();
                std::thread::spawn(move || {
                    let r = server.prompt(&params);
                    server.reply(&id, r);
                });
            } else {
                let r = self.handle(&method, &params);
                // A loaded conversation is known by the question, a new one by the answer.
                let named = |v: &Value| v["sessionId"].as_str().map(str::to_owned);
                let after =
                    r.as_ref().ok().and_then(|v| if method == "session/load" { named(&params) } else { named(v) });
                self.reply(&id, r);
                if let Some(session) = after {
                    self.opened(&session);
                }
            }
        }
        for c in lock(&self.cancels).values() {
            c.cancel();
        }
        Ok(())
    }

    fn handle(self: &Arc<Self>, method: &str, p: &Value) -> Result<Value, Failure> {
        let id = || p["sessionId"].as_str().ok_or_else(|| bad("sessionId is missing"));
        match method {
            "initialize" => Ok(json!({
                "protocolVersion": 1,
                "agentInfo": {"name": "grandphysics", "title": "Physics Assistant", "version": env!("CARGO_PKG_VERSION")},
                "agentCapabilities": {
                    "loadSession": true,
                    "promptCapabilities": {"embeddedContext": true},
                    "sessionCapabilities": {"list": {}, "delete": {}, "close": {}},
                },
                "authMethods": [],
            })),
            "authenticate" => Ok(json!({})),
            "session/new" => {
                let cwd = PathBuf::from(p["cwd"].as_str().unwrap_or("."));
                let id = self.fresh_id();
                self.open(Conversation::new(id.clone(), cwd));
                Ok(json!({"sessionId": id, "configOptions": self.options()}))
            }
            "session/load" => {
                let id = id()?;
                let talk = self.archive().load(id).ok_or_else(|| bad("this conversation is gone"))?;
                for t in &talk.turns {
                    for (kind, text) in [("user_message_chunk", &t.ask), ("agent_message_chunk", &t.answer)] {
                        let content = json!({"type": "text", "text": text});
                        self.update(id, &json!({"sessionUpdate": kind, "content": content}));
                    }
                }
                self.open(talk);
                Ok(json!({"configOptions": self.options()}))
            }
            "session/list" => {
                let cwd = p["cwd"].as_str().map(Path::new);
                let all: Vec<_> =
                    self.archive().list().into_iter().filter(|c| cwd.is_none_or(|d| d == c.cwd)).collect();
                let one = |c: &Conversation| json!({"sessionId": c.id, "cwd": c.cwd, "title": c.title(), "updatedAt": date(c.updated)});
                Ok(json!({"sessions": all.iter().map(one).collect::<Vec<_>>()}))
            }
            "session/delete" => {
                let id = id()?;
                self.close(id);
                self.archive().delete(id);
                Ok(json!({}))
            }
            "session/close" => {
                self.close(id()?);
                Ok(json!({}))
            }
            "session/set_config_option" => {
                let value = p["value"].as_str().unwrap_or("");
                self.choose(p["configId"].as_str().unwrap_or(""), value)?;
                Ok(json!({"configOptions": self.options()}))
            }
            _ => Err(Failure(-32601, format!("no method {method:?}"))),
        }
    }

    fn archive(&self) -> Archive {
        Archive(self.home.join("chats"))
    }

    fn fresh_id(&self) -> String {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros());
        format!("{t:x}-{n}")
    }

    fn close(&self, id: &str) {
        if let Some(c) = lock(&self.cancels).remove(id) {
            c.cancel();
        }
        lock(&self.sessions).remove(id);
    }

    fn open(self: &Arc<Self>, talk: Conversation) {
        // Windows on the same project share its library, which takes a second to read.
        let agent = lock(&self.agents)
            .entry(talk.cwd.clone())
            .or_insert_with(|| {
                let mut a = Agent::new(talk.cwd.clone());
                a.learner = Some(self.home.join("learner.md"));
                Arc::new(a)
            })
            .clone();
        let id = talk.id.clone();
        let session = Session { talk, cancel: Cancel::default(), agent };
        lock(&self.sessions).insert(id, Arc::new(Mutex::new(session)));
    }

    /// What can wait until the editor knows the session.
    fn opened(self: &Arc<Self>, id: &str) {
        let commands: Vec<_> = COMMANDS
            .iter()
            .map(|(name, about, wants)| {
                let mut c = json!({"name": name, "description": about});
                if !wants.is_empty() {
                    c["input"] = json!({"hint": wants});
                }
                c
            })
            .collect();
        self.update(id, &json!({"sessionUpdate": "available_commands_update", "availableCommands": commands}));
        let Some(session) = lock(&self.sessions).get(id).cloned() else { return };
        let (server, agent) = (self.clone(), lock(&session).agent.clone());
        // The first question then finds the library read and the model ready.
        std::thread::spawn(move || {
            agent.tools.knowledge();
            let (settings, _) = server.settings();
            if settings.mode == Mode::Local
                && let Ok(chat) = server.chat(&settings)
            {
                agent.warm_up(&*chat, &Cancel::default());
            }
        });
    }

    fn settings(&self) -> (Settings, Option<String>) {
        Settings::load(&self.home.join("ai.json"))
    }

    /// The model of the settings. It stays open until the settings name another one.
    fn chat(&self, s: &Settings) -> Result<Arc<dyn Chat>, Problem> {
        let mut model = lock(&self.model);
        let same = |m: &Model| {
            m.settings.mode == s.mode
                && m.settings.local == s.local
                && m.settings.cloud == s.cloud
                && m.settings.limits == s.limits
        };
        if let Some(m) = model.as_ref().filter(|m| same(m)) {
            return Ok(m.chat.clone());
        }
        // The old model gives its memory back before the new one takes its own.
        *model = None;
        let chat: Arc<dyn Chat> = Arc::from((self.connect)(s)?);
        *model = Some(Model { settings: s.clone(), chat: chat.clone() });
        Ok(chat)
    }

    fn options(&self) -> Value {
        let (s, _) = self.settings();
        let store = Store::default();
        let mut models: Vec<Value> = vec![{
            let best =
                gp_ai::chat::local_choice(&Settings::default(), &store).map_or("Local model", |m| m.name.as_str());
            json!({"value": "local", "name": format!("{best} (best fit)"), "description": "The best model on this computer that fits it"})
        }];
        for m in catalog::all().iter().filter(|m| store.state(m) == State::Ready) {
            models.push(json!({"value": format!("local:{}", m.id), "name": format!("{} (local)", m.name), "description": m.about}));
        }
        let p = s.cloud.provider;
        for m in &p.info().models {
            models.push(json!({"value": format!("cloud:{}", m.id), "name": format!("{} (cloud)", m.name),
                               "description": format!("Sends the conversation to {} with your key", p.info().name)}));
        }
        let now = match s.mode {
            Mode::Cloud => format!("cloud:{}", s.cloud.model(p)),
            Mode::Local => s.local.model.as_ref().map_or_else(|| "local".into(), |m| format!("local:{m}")),
        };
        if !models.iter().any(|m| m["value"] == now.as_str()) {
            models.push(json!({"value": now, "name": now.split_once(':').map_or(now.as_str(), |(_, m)| m)}));
        }
        let level = |v: &str, name: &str, about: &str| json!({"value": v, "name": name, "description": about});
        json!([
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": now, "options": models},
            {"id": "thinking", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": s.thinking,
             "options": [level("quick", "Quick", "Answers at once"), level("balanced", "Balanced", "Thinks a little first"),
                         level("deep", "Deep", "Thinks long, for hard questions")]},
        ])
    }

    /// The choice goes into the same settings that the settings page shows.
    fn choose(&self, option: &str, value: &str) -> Result<(), Failure> {
        let (mut s, _) = self.settings();
        match (option, value.split_once(':')) {
            ("thinking", _) => {
                s.thinking = serde_json::from_value::<Thinking>(value.into()).map_err(|e| bad(e.to_string()))?;
            }
            ("model", None) if value == "local" => (s.mode, s.local.model) = (Mode::Local, None),
            ("model", Some(("local", m))) => (s.mode, s.local.model) = (Mode::Local, Some(m.into())),
            ("model", Some(("cloud", m))) => {
                s.mode = Mode::Cloud;
                s.cloud.models.insert(s.cloud.provider, m.into());
            }
            _ => return Err(bad(format!("{option:?} cannot be {value:?}"))),
        }
        s.save(&self.home.join("ai.json")).map_err(|e| Failure(-32603, e.to_string()))
    }

    fn prompt(self: &Arc<Self>, p: &Value) -> Result<Value, Failure> {
        let id = p["sessionId"].as_str().unwrap_or("");
        let session = lock(&self.sessions).get(id).cloned().ok_or_else(|| bad("no such session"))?;
        let mut session = lock(&session);
        let cancel = Cancel::default();
        session.cancel = cancel.clone();
        lock(&self.cancels).insert(id.to_owned(), cancel.clone());

        let (settings, note) = self.settings();
        let mut window = Window {
            server: self,
            session: id,
            found: None,
            share: 0,
            sum: None,
            looks: String::new(),
            call: String::new(),
            stars: Stars::default(),
        };
        if let Some(n) = note {
            window.on(Event::Text(format!("*{n}*\n\n")));
        }
        let first = session.talk.turns.is_empty();
        let agent = if settings.privacy.remember {
            session.agent.clone()
        } else {
            Arc::new(Agent { tools: session.agent.tools.clone(), learner: None, parts: session.agent.parts })
        };
        let result = self.chat(&settings).and_then(|chat| {
            let (text, attached) = content(&p["prompt"], if chat.is_small() { 6000 } else { 60_000 });
            let scene = OpenScene::read(&self.home).map(|o| o.scene);
            let ask = Ask { text: &text, scene: scene.as_deref(), attached: &attached };
            let stand_in = || gp_ai::chat::stand_in(&settings);
            agent.respond(&*chat, &stand_in, &settings, &mut session.talk, &ask, &cancel, &mut window)
        });
        let stop = match result {
            Ok(a) if a.cancelled => "cancelled",
            Ok(_) => "end_turn",
            // The learner reads what to do next in the conversation itself, not in a technical error.
            Err(e) => {
                let advice = e.advice();
                let link = if advice.contains("AI settings") {
                    "\n\n[Open the AI settings](grandphysics://settings)"
                } else {
                    ""
                };
                window.on(Event::Text(format!("**{}**\n\n{advice}{link}", e.message)));
                "end_turn"
            }
        };
        window.settle();
        window.finish_text();
        if first && !session.talk.turns.is_empty() {
            self.update(id, &json!({"sessionUpdate": "session_info_update", "title": session.talk.title()}));
        }
        if settings.privacy.keep_history && !session.talk.turns.is_empty() {
            let _ = self.archive().save(&session.talk);
        }
        Ok(json!({"stopReason": stop}))
    }

    fn reply(&self, id: &Value, r: Result<Value, Failure>) {
        let m = match r {
            Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
            Err(Failure(code, message)) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
            }
        };
        self.send(&m);
    }
}

impl<W: Write> Server<W> {
    fn send(&self, m: &Value) {
        let mut out = lock(&self.out);
        // When the editor is gone, the input closes too and ends the program.
        let _ = writeln!(out, "{m}").and_then(|()| out.flush());
    }

    fn update(&self, session: &str, update: &Value) {
        self.send(
            &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}),
        );
    }

    /// Asks the editor and waits for the learner.
    fn request(&self, method: &str, params: &Value) -> Option<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (send, receive) = channel();
        lock(&self.waiting).insert(id, send);
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        receive.recv_timeout(Duration::from_secs(3600)).ok()
    }
}

/// The learner's words, and what they attached, cut to what the model can hold.
fn content(blocks: &Value, max: usize) -> (String, String) {
    let (mut text, mut attached, mut left) = (String::new(), String::new(), max);
    let mut attach = |name: &str, body: &str| {
        let body = clip(body, left);
        left = left.saturating_sub(body.len());
        attached.push_str(&format!("File {name}:\n```\n{body}\n```\n"));
    };
    for b in blocks.as_array().into_iter().flatten() {
        match b["type"].as_str() {
            Some("text") => text += b["text"].as_str().unwrap_or(""),
            Some("resource") => {
                let r = &b["resource"];
                attach(
                    r["uri"].as_str().unwrap_or("").rsplit('/').next().unwrap_or(""),
                    r["text"].as_str().unwrap_or(""),
                );
            }
            Some("resource_link") => {
                let uri = b["uri"].as_str().unwrap_or("");
                let name = b["name"].as_str().unwrap_or(uri);
                let path = uri.strip_prefix("file://").map(|p| p.split('#').next().unwrap_or(p));
                // `file:///C:/x` on Windows.
                let path =
                    path.map(|p| if p.as_bytes().get(2) == Some(&b':') { &p[1..] } else { p }.replace("%20", " "));
                if let Some(body) = path.and_then(|p| std::fs::read_to_string(p).ok()) {
                    attach(name, &body);
                }
                text += name;
            }
            _ => {}
        }
    }
    (text, attached)
}

/// The agent on standard input and output.
pub fn run() -> std::io::Result<()> {
    let server = Server::new(std::io::stdout(), gp_local::store::home(), Box::new(gp_ai::connect));
    server.serve(std::io::stdin().lock())
}

/// Deletes what the assistant keeps: all conversations, and what it knows about the learner.
pub fn forget_everything(home: &Path) -> usize {
    let n = Archive(home.join("chats")).clear();
    let _ =
        std::fs::remove_file(if home == gp_local::store::home() { Learner::path() } else { home.join("learner.md") });
    n
}

#[cfg(test)]
mod tests {
    use super::Stars;

    #[test]
    fn a_formula_keeps_its_stars_as_dots() {
        for (text, shown) in [
            ("T = 2*pi*sqrt(L/g)", "T = 2·pi·sqrt(L/g)"),
            ("(a+b)*(c) is *not* **bold (x)** here", "(a+b)·(c) is *not* **bold (x)** here"),
            ("`2*pi` and 3*", "`2*pi` and 3*"),
            ("* one\n* two", "* one\n* two"),
        ] {
            let mut whole = Stars::default();
            assert_eq!(whole.pass(text) + &whole.rest(), shown);
            let mut pieces = Stars::default();
            let parts: String = text.chars().map(|c| pieces.pass(&c.to_string())).collect();
            assert_eq!(parts + &pieces.rest(), shown);
        }
    }
}
