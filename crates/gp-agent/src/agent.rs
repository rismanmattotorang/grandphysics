//! The loop around the model: evidence before it answers, tools while it works, checks after it.
//!
//! The same loop serves every model. A small one also gets a shorter tool list, its slips corrected,
//! a limit on its reasoning, and the long tasks (a new simulation, a proof) driven by the program.

use crate::memory::{Conversation, Learner, Quiz, Turn, fit, now};
use crate::tools::{self, Fact};
use crate::{check, gate, math, notes};
use gp_ai::{Author, Chat, Kind, Problem, Settings};
use gp_know::Query;
use gp_local::{Cancel, ChatRequest, Delta, Message, Stop, Thinking, ToolCall, Usage};
use gp_scene::SceneSpec;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

/// What happens while an answer is written.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The model reads the conversation: tokens read, and tokens in all.
    Reading(usize, usize),
    Thinking(String),
    Text(String),
    ToolStarted {
        id: String,
        name: String,
        title: String,
        args: Value,
    },
    /// `place` is a file and a line that the learner can open.
    ToolEnded {
        id: String,
        ok: bool,
        text: String,
        place: Option<(PathBuf, u32)>,
    },
}

/// The call that stands for the search that the program makes before it asks the model.
pub const LOOK: &str = "look";

/// The side of the learner: a window or a terminal.
pub trait Host {
    fn on(&mut self, event: Event);
    /// Asks the learner before something is written to the project.
    fn allow(&mut self, _what: &str) -> bool {
        false
    }
    /// Whether a link to a file can be opened.
    fn links(&self) -> bool {
        false
    }
}

/// Which parts of the harness run. Measurements switch them off one by one.
#[derive(Clone, Copy, Debug)]
pub struct Parts {
    pub evidence: bool,
    pub tools: bool,
    pub checks: bool,
    /// Results that the program works out before a small model reads the question.
    pub results: bool,
    /// Most tokens of reasoning for a small model, in place of what the settings give.
    pub thoughts: Option<usize>,
}

impl Default for Parts {
    fn default() -> Self {
        Self { evidence: true, tools: true, checks: true, results: true, thoughts: None }
    }
}

pub struct Agent {
    pub tools: Arc<gp_mcp::Tools>,
    /// The file about the learner. `None` keeps nothing.
    pub learner: Option<PathBuf>,
    pub parts: Parts,
}

pub struct Ask<'a> {
    pub text: &'a str,
    /// The id of the scene that the learner has open.
    pub scene: Option<&'a str>,
    /// Files and selections that the learner attached.
    pub attached: &'a str,
}

#[derive(Debug, Default)]
pub struct Answer {
    /// Everything that the learner saw.
    pub text: String,
    /// The model's last words alone.
    pub last: String,
    pub facts: Vec<Fact>,
    pub usage: Usage,
    pub steps: usize,
    pub cancelled: bool,
}

const SMALL: &str = "You are the physics tutor in GrandPhysics. Answer the question first, then explain it to a learner in a few short sentences.
- Work out every number with `calculate`. Use `run_scene` or `sweep` when a simulation fits the question.
- The notes before a question come from a library of physics that is proved in Lean. Use only what fits the question. Cite a declaration by its full name in backticks, and never invent a name.
- When the notes do not fit, call `find_knowledge` with the terms of the field. Say so when you do not know.
- Write formulas in plain characters, such as T = 2π√(L/g). Do not write LaTeX.";

const LARGE: &str = "You are the physics tutor in GrandPhysics, an app where learners run simulations whose laws are proved in Lean.

Answer the question first. Then explain the idea to a learner, as briefly as the question allows. When the learner is working something out, guide them instead of giving the result away.

Ground what you say. Take numbers from calculate, run_scene and sweep. Take statements from find_knowledge and read_declaration, and cite a declaration by its full name in backticks. A run measures a law, and only a theorem proves it, so say which of the two you have. When you rely on your own knowledge, say that.

The notes before a question come from a search of the library. They may miss the point, so search again in the terms of the field when they do. The app itself lists the calculations, runs and theorems below your answer, so do not add such a list.

Write Markdown with formulas in plain characters, such as T = 2π√(L/g). The app cannot show LaTeX.";

/// For a local model that cannot use tools. The notes, the checks and the grounds still work.
const NO_TOOLS: &str = "You are the physics tutor in GrandPhysics. Answer the question first, then explain it to a learner in a few short sentences.
- The notes before a question come from a library of physics that is proved in Lean. Use only what fits the question. Cite a declaration by its full name in backticks, and never invent a name.
- Write formulas in plain characters, such as T = 2π√(L/g). Do not write LaTeX.";

const PLAIN: &str =
    "You are a physics tutor. Answer the question first, then explain it to a learner in a few short sentences.";

/// For a small model when the program has already worked out the result.
const EXPLAIN: &str = "You are a physics tutor. Before each question come notes that a program looked up and worked out. \
Their numbers are right. Pick the note that fits the question and answer with its result and unit, in one to three short sentences.";

const MATCH: &str = "You match questions to theorems of a physics library.";

/// How often an explanation of a worked result is sent back.
const REFUSALS: usize = 2;
/// How often the same words may come back before the loop ends.
const MAX_REPEATS: usize = 2;
/// Rounds of repair for a simulation or a proof.
const DRAFTS: usize = 4;

/// Something that the learner asks for by name.
#[derive(Debug, PartialEq)]
enum Job<'a> {
    Answer,
    Quiz(&'a str),
    Scene(&'a str),
    Prove(&'a str),
    Role(&'static str, &'static str, &'a str),
    Note(&'a str),
    ShowMemory,
    Forget,
}

/// The commands that a host can offer, each with what it does and what it expects.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("quiz", "Predict first, then let the simulator answer", "topic, or nothing for any"),
    ("scene", "Build a simulation that passes every law check", "the system to simulate"),
    ("prove", "State and prove a law in Lean", "the claim"),
    ("tutor", "Learn a topic by predicting", "topic"),
    ("experiment", "Look for a pattern with the simulator", "what to find out"),
    ("referee", "Sort a claim into proved, measured and open", "the claim"),
    ("memory", "Show what the assistant remembers about you", ""),
    ("forget", "Delete what the assistant remembers about you", ""),
];

fn job(text: &str) -> Job<'_> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix('/') {
        let (name, rest) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let rest = rest.trim();
        return match name {
            "quiz" => Job::Quiz(rest),
            "memory" => Job::ShowMemory,
            "forget" => Job::Forget,
            _ if rest.is_empty() => Job::Answer,
            "scene" => Job::Scene(rest),
            "prove" => Job::Prove(rest),
            "tutor" => Job::Role("tutor", "topic", rest),
            "experiment" => Job::Role("experimenter", "question", rest),
            "referee" => Job::Role("referee", "claim", rest),
            _ => Job::Answer,
        };
    }
    let low = text.to_lowercase();
    let starts = |all: &[&str]| all.iter().any(|w| low.starts_with(w));
    if low.len() != text.len() || text.contains('\n') {
        return Job::Answer;
    }
    for lead in ["remember that ", "remember: ", "please remember that "] {
        if low.starts_with(lead) {
            return Job::Note(&text[lead.len()..]);
        }
    }
    if starts(&["quiz me", "test me"]) {
        let topic = ["quiz me", "test me"].iter().find_map(|l| low.strip_prefix(l)).unwrap_or("").trim_start();
        let topic = topic.strip_prefix("on ").or_else(|| topic.strip_prefix("about ")).unwrap_or(topic);
        return Job::Quiz(text[text.len() - topic.len()..].trim_end_matches(['.', '!', '?']));
    }
    let asks = starts(&["make ", "build ", "create ", "write ", "design ", "draw ", "please make ", "please build "]);
    let thing = ["simulation", "scene", "animation"].iter().any(|w| low.contains(w));
    if asks && thing {
        return Job::Scene(text);
    }
    if low.starts_with("prove ") && low.contains("lean") {
        return Job::Prove(text);
    }
    Job::Answer
}

/// A model with a stand-in for the time when it cannot be reached.
struct Line<'a> {
    first: &'a dyn Chat,
    other: Option<Box<dyn Chat>>,
    stand_in: &'a dyn Fn() -> Option<Box<dyn Chat>>,
}

impl Line<'_> {
    fn chat(&self) -> &dyn Chat {
        self.other.as_deref().unwrap_or(self.first)
    }
}

/// Collects what the learner sees and passes it on.
struct Screen<'a> {
    host: &'a mut dyn Host,
    shown: String,
    math: math::Stream,
}

impl Screen<'_> {
    fn write(&mut self, t: &str) {
        let t = self.math.push(t);
        self.put(t);
    }
    fn flush(&mut self) {
        let t = self.math.rest();
        self.put(t);
    }
    fn put(&mut self, t: String) {
        if !t.is_empty() {
            self.shown += &t;
            self.host.on(Event::Text(t));
        }
    }
    /// A remark of the program, apart from the model's words.
    fn say(&mut self, t: &str) {
        self.flush();
        let gap = if self.shown.is_empty() || self.shown.ends_with("\n\n") { "" } else { "\n\n" };
        self.put(format!("{gap}{t}"));
    }
}

impl Agent {
    pub fn new(root: PathBuf) -> Self {
        Self { tools: Arc::new(gp_mcp::Tools::new(root)), learner: None, parts: Parts::default() }
    }

    fn system(&self, chat: &dyn Chat) -> &'static str {
        match (self.parts.tools && chat.uses_tools(), chat.is_small()) {
            (true, true) => SMALL,
            (true, false) => LARGE,
            (false, _) if self.parts.evidence => NO_TOOLS,
            _ => PLAIN,
        }
    }

    fn specs(&self, chat: &dyn Chat) -> Vec<gp_local::ToolSpec> {
        if self.parts.tools && chat.uses_tools() { tools::specs(chat.is_small()) } else { vec![] }
    }

    /// Lets a local model read the part that never changes, so that the first question starts faster.
    pub fn warm_up(&self, chat: &dyn Chat, cancel: &Cancel) {
        let req = ChatRequest {
            messages: vec![Message::system(self.system(chat)), Message::user("Hello")],
            tools: self.specs(chat),
            thinking: Thinking::Quick,
            reasoning_limit: None,
            max_tokens: 1,
        };
        let _ = chat.chat(&req, cancel, &mut |_| {});
    }

    fn learner(&self) -> Learner {
        self.learner.as_deref().map(Learner::load).unwrap_or_default()
    }

    fn learn(&self, change: impl FnOnce(&mut Learner)) {
        if let Some(path) = &self.learner {
            let mut l = Learner::load(path);
            change(&mut l);
            let _ = l.save(path);
        }
    }

    /// What the library knows about a question, and the topics that the question names.
    fn evidence(&self, ask: &Ask, before: Option<&str>, small: bool) -> (String, Vec<String>) {
        let k = self.tools.knowledge();
        let words = ask.text.split_whitespace().count();
        // "And on the Moon?" means nothing without the question before it.
        let query = match before {
            Some(b) if words < 7 => format!("{} {}", tools::clip(b, 300), ask.text),
            _ => tools::clip(ask.text, 1000),
        };
        let named = k.concepts_in(&query);
        let topics: Vec<String> =
            named.iter().filter_map(|n| k.graph().nodes.get(*n as usize)).map(|n| n.title.clone()).collect();
        if !self.parts.evidence || (words < 3 && named.is_empty() && ask.scene.is_none()) {
            return (String::new(), topics);
        }
        // A small model gets more of them in fewer words. The right one is often not the first.
        let (limit, max_chars, each) = if small { (8, 4800, 220) } else { (8, 6000, 800) };
        let found = k.search(&Query { text: &query, scene: ask.scene, limit, max_chars });
        let mut s = String::new();
        // The open scene matters when the learner points at it, or when the search finds it too.
        let low = format!(" {} ", ask.text.to_lowercase().replace(['?', '.', ',', '!', '\''], " "));
        let points = ["this", "here", "it", "these", "slider", "sliders", "simulation", "scene", "stage"];
        let open = ask.scene.filter(|s| {
            points.iter().any(|w| low.contains(&format!(" {w} "))) || found.iter().any(|p| p.id == format!("scene:{s}"))
        });
        let mut scene = open.map(str::to_owned);
        for p in &found {
            match p.id.strip_prefix("scene:") {
                Some(id) => scene = scene.or_else(|| Some(id.to_owned())),
                None => {
                    let name = p.id.strip_prefix("decl:").map_or_else(|| p.title.clone(), |n| format!("`{n}`"));
                    let _ = writeln!(
                        s,
                        "- {name}: {}",
                        tools::clip(&p.text.split_whitespace().collect::<Vec<_>>().join(" "), each)
                    );
                }
            }
        }
        if let Some(card) = scene.as_deref().and_then(tools::card) {
            let open = if open.is_some() { "The learner has this open. " } else { "" };
            let _ = writeln!(s, "- {open}{card}");
        }
        (s, topics)
    }

    /// The user's turn: notes first and the question last, where a small model looks.
    fn compose(&self, ask: &Ask, evidence: &str, topics: &[String], extra: &str) -> String {
        let mut s = String::new();
        if !evidence.is_empty() {
            let _ = write!(s, "Notes from the library, which may not fit:\n{evidence}\n");
        }
        let learner = self.learner().brief(topics);
        if !learner.is_empty() {
            let _ = write!(s, "About the learner:\n{learner}\n");
        }
        if !ask.attached.is_empty() {
            let _ = write!(s, "The learner attached:\n{}\n\n", ask.attached);
        }
        if !extra.is_empty() {
            let _ = write!(s, "{extra}\n\n");
        }
        if s.is_empty() { ask.text.to_owned() } else { format!("{s}Question: {}", ask.text) }
    }

    /// Answers one message and adds it to the conversation.
    #[allow(clippy::too_many_arguments)]
    pub fn respond(
        &self,
        chat: &dyn Chat,
        stand_in: &dyn Fn() -> Option<Box<dyn Chat>>,
        settings: &Settings,
        talk: &mut Conversation,
        ask: &Ask,
        cancel: &Cancel,
        host: &mut dyn Host,
    ) -> Result<Answer, Problem> {
        let mut screen = Screen { host, shown: String::new(), math: math::Stream::default() };
        let mut line = Line { first: chat, other: None, stand_in };
        let mut out = Answer::default();
        let length = talk.messages.len();
        let small = chat.is_small();
        let done = match job(ask.text) {
            Job::ShowMemory => {
                self.show_memory(&mut screen);
                Ok(())
            }
            Job::Forget => {
                if let Some(p) = &self.learner {
                    let _ = std::fs::remove_file(p);
                }
                screen.say("I have forgotten what I knew about you. Conversations are kept apart, and you can delete them in the history.");
                Ok(())
            }
            Job::Note(n) => {
                screen.say(if self.learner.is_some() {
                    "I will remember that. `/memory` shows what I know, and `/forget` deletes it."
                } else {
                    "The assistant's memory is off in the AI settings, so I did not keep this."
                });
                self.learn(|l| l.note(n));
                Ok(())
            }
            Job::Quiz(topic) => {
                self.start_quiz(topic, talk, &mut screen);
                Ok(())
            }
            Job::Answer if talk.quiz.is_some() && self.judge(ask.text, talk, &mut screen) => Ok(()),
            Job::Scene(what) if small => self.author_scene(chat, what, cancel, &mut screen, &mut out),
            Job::Prove(what) if small => self.author_proof(chat, what, cancel, &mut screen, &mut out),
            // A small model tutors best when the program asks and the simulator answers.
            Job::Role("tutor", _, topic) if small => {
                self.start_quiz(topic, talk, &mut screen);
                Ok(())
            }
            j => {
                let role = |name: &str, key: &str, v: &str| {
                    gp_mcp::role(name, &json!({key: v})).unwrap_or_else(|_| v.to_owned())
                };
                let text = match j {
                    Job::Scene(what) => role("scene-author", "request", what),
                    Job::Prove(what) => role("prover", "claim", what),
                    Job::Role(name, key, what) => role(name, key, what),
                    _ => ask.text.to_owned(),
                };
                let ask = Ask { text: &text, ..*ask };
                self.converse(&mut line, settings, talk, &ask, cancel, &mut screen, &mut out)
            }
        };
        screen.flush();
        out.text = std::mem::take(&mut screen.shown);
        if let Err(e) = done {
            // A failed question leaves no half turn behind.
            talk.messages.truncate(length);
            return Err(e);
        }
        if talk.messages.len() == length {
            talk.messages.push(Message::user(ask.text));
            talk.messages.push(Message::assistant(out.text.clone()));
        }
        talk.turns.push(Turn { ask: ask.text.to_owned(), answer: out.text.clone() });
        talk.updated = now();
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn converse(
        &self,
        line: &mut Line,
        settings: &Settings,
        talk: &mut Conversation,
        ask: &Ask,
        cancel: &Cancel,
        screen: &mut Screen,
        out: &mut Answer,
    ) -> Result<(), Problem> {
        let small = line.chat().is_small();
        if small && self.parts.results && ask.attached.is_empty() && talk.quiz.is_none() {
            let found = notes::named(&self.tools, ask.text, ask.scene, 6);
            if !found.is_empty() {
                return self.pick(line.chat(), talk, ask, &found, cancel, screen, out);
            }
            let found = notes::results(&self.tools, ask.text, ask.scene);
            if !found.is_empty() {
                return self.explain(line.chat(), settings, talk, ask, found, cancel, screen, out);
            }
        }
        let before = talk.turns.last().map(|t| t.ask.as_str());
        let query = json!({"question": ask.text});
        let name = "find_knowledge".to_owned();
        let look = |screen: &mut Screen, e| {
            if self.parts.evidence {
                screen.host.on(e)
            }
        };
        look(screen, Event::ToolStarted { id: LOOK.into(), name, title: "Look in the library".into(), args: query });
        let (evidence, topics) = self.evidence(ask, before, small);
        let text = if evidence.is_empty() { "Nothing fits this question.".into() } else { evidence.clone() };
        look(screen, Event::ToolEnded { id: LOOK.into(), ok: true, text, place: None });
        let waiting = talk.quiz.as_ref().and_then(|q| gp_sim::catalog().into_iter().find(|s| s.id == q.scene));
        let extra = waiting.and_then(|s| s.challenge).map_or_else(String::new, |c| {
            format!(
                "The learner still has to answer this: {} Give a hint at most, and do not give the answer away.",
                c.ask
            )
        });
        let start = talk.messages.len();
        talk.messages.push(Message::user(self.compose(ask, &evidence, &topics, &extra)));

        let mut seen: Vec<(String, Value, String)> = vec![];
        let (mut repeats, mut closing, mut closed, mut repaired, mut nudged, mut counted) =
            (0, false, false, false, false, false);
        // One budget for the whole question, or each step would think anew.
        let mut thoughts = self.parts.thoughts.unwrap_or(match settings.thinking {
            Thinking::Quick => 0,
            // More did not help in our measurements, and a processor writes slowly.
            Thinking::Balanced if small => 512,
            Thinking::Balanced => 1024,
            Thinking::Deep => 4096,
        });
        loop {
            let chat = line.chat();
            let small = chat.is_small();
            let room = chat.context().saturating_sub(settings.limits.answer_tokens + thoughts + 1200).max(1500);
            fit(&mut talk.messages, room);
            let mut messages = vec![Message::system(self.system(chat))];
            messages.extend(talk.messages.iter().cloned());
            let req = ChatRequest {
                messages,
                // A small model that still asks for tools after the last one gets a prompt without them, so it has to
                // answer. Cloud providers refuse a conversation with calls and no tools.
                tools: if closed && small { vec![] } else { self.specs(chat) },
                thinking: settings.thinking,
                reasoning_limit: small.then_some(thoughts),
                max_tokens: settings.limits.answer_tokens,
            };
            let mut wrote = false;
            let reply = chat.chat(&req, cancel, &mut |d| match d {
                Delta::Text(t) => {
                    wrote |= !t.trim().is_empty();
                    screen.write(&t);
                }
                Delta::Reasoning(t) => screen.host.on(Event::Thinking(t)),
                Delta::Reading(a, b) => screen.host.on(Event::Reading(a, b)),
            });
            let reply = match reply {
                Ok(r) => r,
                Err(e) if e.is_passing() && !wrote && line.other.is_none() => {
                    let Some(other) = (line.stand_in)() else { return Err(e) };
                    screen.say(&format!("*{} {} answers in its place.*\n\n", e.message, other.name()));
                    line.other = Some(other);
                    continue;
                }
                Err(e) => return Err(e),
            };
            screen.flush();
            out.usage = add(out.usage, reply.usage);
            let message = reply.message;
            thoughts = thoughts.saturating_sub(crate::memory::tokens(&message.reasoning));
            if small && thoughts > 0 && !message.calls.is_empty() {
                // After a tool, a small model needs a moment to think and no more.
                thoughts = thoughts.min(256);
            }
            let (text, mut calls) = (math::plain(message.text.trim()), message.calls.clone());
            talk.messages.push(message);
            // A small model may write its whole answer and then ask for a result that it already has.
            let again =
                !calls.is_empty() && calls.iter().all(|c| seen.iter().any(|(n, a, _)| *n == c.name && *a == c.args));
            if small && again && text.len() >= if repeats == 0 { 200 } else { 1 } {
                calls.clear();
                if let Some(m) = talk.messages.last_mut() {
                    m.calls.clear();
                    m.raw = None;
                }
            }
            if reply.stop == Stop::Cancelled {
                out.cancelled = true;
                // Half a tool call would confuse the next question.
                if let Some(m) = talk.messages.last_mut() {
                    m.calls.clear();
                    m.raw = None;
                    if m.text.trim().is_empty() {
                        m.text = "(The learner stopped this answer.)".into();
                    }
                }
                break;
            }
            if calls.is_empty() {
                out.last.clone_from(&text);
                if text.is_empty() && !nudged {
                    nudged = true;
                    talk.messages.push(Message::user("Give your answer now."));
                    continue;
                }
                match reply.stop {
                    Stop::Length => screen.say("*The answer reached its length limit. Ask me to go on, or raise the limit in the AI settings.*"),
                    Stop::Circles => screen.say("*The model began to repeat itself, so I stopped it. Ask again in other words, or choose a larger model.*"),
                    _ => {}
                }
                let problems = if self.parts.checks { self.problems(&text) } else { vec![] };
                if !problems.is_empty() && !repaired && !matches!(reply.stop, Stop::Length | Stop::Circles) {
                    repaired = true;
                    let list = problems.join(". ");
                    screen.say(&format!(
                        "*A check of this answer found a mistake: {list}. Here is a corrected answer.*\n\n"
                    ));
                    let order = format!(
                        "A check of your answer found: {list}. Write the corrected answer. Do not mention the check."
                    );
                    talk.messages.push(Message::user(order));
                    continue;
                }
                if self.parts.checks && problems.is_empty() && out.facts.is_empty() {
                    // The program has just worked out these equations itself, so they are as good as a tool's.
                    let sums = check::equations(&text).1.into_iter().rev().take(3);
                    out.facts.extend(sums.map(|(formula, value)| Fact::Computed { formula, value }));
                }
                if small
                    && self.parts.checks
                    && self.parts.tools
                    && line.chat().uses_tools()
                    && !counted
                    && reply.stop != Stop::Circles
                    && out.facts.is_empty()
                    && worked_out(ask.text, &text)
                {
                    counted = true;
                    screen
                        .say("*No tool has worked out this number, so do not rely on it yet. I calculate it now.*\n\n");
                    talk.messages
                        .push(Message::user("Check the number with `calculate`, using the formula of your answer. Then write the answer again."));
                    continue;
                }
                if !problems.is_empty() {
                    screen.say(&format!("*Take care, a check still found: {}.*", problems.join(". ")));
                }
                break;
            }
            let mut ended = false;
            for c in &calls {
                out.steps += 1;
                let text = if closing {
                    ended = true;
                    "No more tools. Answer with what you have.".to_owned()
                } else if let Some((_, _, old)) = seen.iter().find(|(n, a, _)| *n == c.name && *a == c.args) {
                    repeats += 1;
                    format!("You already have this result: {old}\nAnswer now.")
                } else {
                    let text = self.run(c, small, settings, screen, out);
                    seen.push((c.name.clone(), c.args.clone(), text.clone()));
                    text
                };
                talk.messages.push(Message::tool(c, text));
            }
            if ended && closed {
                screen.say("*I used all tool steps without reaching an answer. Ask again in another way, or raise the limit in the AI settings.*");
                break;
            }
            closed = ended;
            if (out.steps >= settings.limits.steps || repeats > MAX_REPEATS) && !closing {
                closing = true;
                if let Some(m) = talk.messages.last_mut() {
                    m.text += "\n\nThat was the last tool. Answer now with what you have.";
                }
            }
        }

        // The wrong draft and the order to repair it would only teach the model to repeat them.
        if repaired && small {
            let last = talk.messages.pop();
            while talk.messages.len() > start + 1
                && talk.messages.last().is_some_and(|m| m.role != gp_local::Role::Tool)
            {
                talk.messages.pop();
            }
            talk.messages.extend(last);
        }
        if !(evidence.is_empty() && out.facts.is_empty()) {
            self.ground(screen, out);
        }
        self.meet(topics);
        Ok(())
    }

    /// Lets a small model explain a result that the program has worked out.
    ///
    /// The model sees neither tools nor the conversation. With them it calculates again, and wrongly. The learner
    /// sees its words only after the check.
    #[allow(clippy::too_many_arguments)]
    fn explain(
        &self,
        chat: &dyn Chat,
        settings: &Settings,
        talk: &mut Conversation,
        ask: &Ask,
        notes: Vec<notes::Note>,
        cancel: &Cancel,
        screen: &mut Screen,
        out: &mut Answer,
    ) -> Result<(), Problem> {
        let list: String = notes.iter().map(|n| format!("- {}\n", n.text)).collect();
        let (id, name) = ("worked".to_owned(), "calculate".to_owned());
        let args = json!({"question": ask.text});
        screen.host.on(Event::ToolStarted { id: id.clone(), name, title: "Work out the numbers".into(), args });
        screen.host.on(Event::ToolEnded { id, ok: true, text: list.clone(), place: None });
        let asked = format!("Notes:\n{list}\nQuestion: {}", ask.text);
        let values = |s: &str| -> Vec<f64> { gate::numbers(s).into_iter().map(|n| n.1).collect() };
        let given = values(ask.text);
        let results = |n: &notes::Note| {
            let mut v = values(&n.text);
            v.retain(|r| !given.contains(r));
            v
        };
        let mut known: Vec<f64> = gp_sim::calc::CONSTANTS.iter().map(|c| c.1).collect();
        known.extend(values(&asked));
        let all: Vec<f64> = notes.iter().flat_map(results).collect();
        let mut prompt = asked.clone();
        let mut text = String::new();
        for round in 0..=REFUSALS {
            let req = ChatRequest {
                messages: vec![Message::system(EXPLAIN), Message::user(prompt)],
                tools: vec![],
                // What is already worked out needs no long thought.
                thinking: Thinking::Quick,
                reasoning_limit: None,
                max_tokens: settings.limits.answer_tokens.min(600),
            };
            let reply = chat.chat(&req, cancel, &mut |d| match d {
                Delta::Reading(a, b) => screen.host.on(Event::Reading(a, b)),
                Delta::Reasoning(t) => screen.host.on(Event::Thinking(t)),
                Delta::Text(_) => {}
            })?;
            out.usage = add(out.usage, reply.usage);
            text = math::plain(reply.message.text.trim());
            if reply.stop == Stop::Cancelled {
                out.cancelled = true;
                screen.say(&text);
                talk.messages.push(Message::user(ask.text));
                talk.messages.push(Message::assistant(if text.is_empty() {
                    "(The learner stopped this answer.)".into()
                } else {
                    text
                }));
                return Ok(());
            }
            let invented = gate::invented(&text, &known);
            let problems = self.problems(&text);
            if !self.parts.checks
                || reply.stop == Stop::Done
                    && invented.is_empty()
                    && problems.is_empty()
                    && gate::has_result(&text, &all)
            {
                break;
            }
            // A small model defends what it wrote, so the refused answer goes, and the question comes again with what to mind.
            let problems =
                if problems.is_empty() { String::new() } else { format!(" A check found: {}.", problems.join(". ")) };
            prompt = format!(
                "{asked}\n\nDo not work anything out again. Repeat the result from the note that fits the question, with its unit.{problems}"
            );
            if round == REFUSALS {
                // The number is known, and only the words of the model are wrong. So they go, and the number stays.
                let n = &notes[0];
                text =
                    format!("The model did not explain this well, so here is what the program worked out. {}", n.text);
                if let Some(a) = &n.answer {
                    let _ = write!(text, "\n\nAnswer: {a}");
                }
            }
        }
        screen.say(&text);
        // Only the notes that the answer uses are its grounds.
        let uses = |n: &&notes::Note| gate::has_result(&text, &results(n));
        let used: Vec<_> = notes.iter().filter(uses).flat_map(|n| n.facts.clone()).collect();
        out.facts.extend(used);
        out.last.clone_from(&text);
        talk.messages.push(Message::user(asked));
        talk.messages.push(Message::assistant(text));
        self.ground(screen, out);
        let k = self.tools.knowledge();
        let topics = k.concepts_in(ask.text);
        let titles = topics.iter().filter_map(|n| k.graph().nodes.get(*n as usize)).map(|n| n.title.clone());
        self.meet(titles.collect());
        Ok(())
    }

    /// Lets a small model point at a declaration. It reads a list well and copies a long name badly.
    #[allow(clippy::too_many_arguments)]
    fn pick(
        &self,
        chat: &dyn Chat,
        talk: &mut Conversation,
        ask: &Ask,
        found: &[notes::Named],
        cancel: &Cancel,
        screen: &mut Screen,
        out: &mut Answer,
    ) -> Result<(), Problem> {
        let list: String = found.iter().zip(1..).map(|(n, i)| format!("{i}. {}: {}\n", n.name, n.text)).collect();
        let (name, args) = ("find_knowledge".to_owned(), json!({"question": ask.text}));
        screen.host.on(Event::ToolStarted { id: LOOK.into(), name, title: "Look in the library".into(), args });
        screen.host.on(Event::ToolEnded { id: LOOK.into(), ok: true, text: list.clone(), place: None });
        let prompt = format!(
            "{list}\nQuestion: {}\n\nWhich of these {} answers the question? Write only its number, or 0 if none does.",
            ask.text,
            found.len()
        );
        let req = ChatRequest {
            messages: vec![Message::system(MATCH), Message::user(prompt)],
            tools: vec![],
            thinking: Thinking::Quick,
            reasoning_limit: None,
            max_tokens: 12,
        };
        let reply = chat.chat(&req, cancel, &mut |d| {
            if let Delta::Reading(a, b) = d {
                screen.host.on(Event::Reading(a, b));
            }
        })?;
        out.usage = add(out.usage, reply.usage);
        out.cancelled = reply.stop == Stop::Cancelled;
        let n = gate::numbers(&reply.message.text).first().map_or(0, |n| n.1 as usize);
        let text = match n.checked_sub(1).and_then(|i| found.get(i)) {
            Some(n) => format!("The library has `{}`. {}", n.name, n.text),
            None => {
                let near: Vec<_> = found.iter().take(3).map(|n| format!("`{}`", n.name)).collect();
                format!("I found no declaration that answers this. The nearest ones are {}.", near.join(", "))
            }
        };
        screen.say(&text);
        out.last.clone_from(&text);
        talk.messages.push(Message::user(ask.text));
        talk.messages.push(Message::assistant(text));
        self.ground(screen, out);
        Ok(())
    }

    /// Ends an answer with what it rests on.
    fn ground(&self, screen: &mut Screen, out: &Answer) {
        if self.parts.checks && !out.cancelled {
            let text = check::grounds(&out.last, &out.facts, self.tools.knowledge().library(), screen.host.links());
            screen.say(&format!("---\n**What this rests on**\n{text}"));
        }
    }

    /// Counts the topics that the learner asked about.
    fn meet(&self, topics: Vec<String>) {
        self.learn(|l| {
            for t in topics.into_iter().take(3) {
                *l.topics.entry(t).or_default() += 1;
            }
        });
    }

    /// What is wrong with an answer, in words for the model and the learner.
    fn problems(&self, text: &str) -> Vec<String> {
        let mut all = check::arithmetic(text);
        let unknown = check::names(text, self.tools.knowledge().library()).unknown;
        all.extend(unknown.iter().map(|n| format!("the library has no declaration `{n}`")));
        all.truncate(3);
        all
    }

    fn run(&self, c: &ToolCall, small: bool, settings: &Settings, screen: &mut Screen, out: &mut Answer) -> String {
        screen.flush();
        screen.host.on(Event::ToolStarted {
            id: c.id.clone(),
            name: c.name.clone(),
            title: tools::title(&c.name, &c.args),
            args: c.args.clone(),
        });
        let result = if c.name == "remember" {
            if settings.privacy.remember && self.learner.is_some() {
                self.learn(|l| l.note(c.args["note"].as_str().unwrap_or("")));
                Ok(tools::Done { text: "Kept.".into(), fact: None, place: None })
            } else {
                Err(anyhow::anyhow!("the learner has switched memory off"))
            }
        } else if c.name == "save_scene"
            && !screen.host.allow("Save this simulation in the folder `scenes` of the project")
        {
            Err(anyhow::anyhow!("the learner does not want this file to be saved"))
        } else {
            tools::call(&self.tools, &c.name, &c.args, small)
        };
        let mut place = None;
        let (ok, text) = match result {
            Ok(d) => {
                place = d.place;
                out.facts.extend(d.fact);
                (true, d.text)
            }
            Err(e) => (false, format!("Error: {e:#}")),
        };
        screen.host.on(Event::ToolEnded { id: c.id.clone(), ok, text: text.clone(), place });
        text
    }

    fn show_memory(&self, screen: &mut Screen) {
        let Some(path) = &self.learner else {
            screen.say("The assistant's memory is off in the AI settings. Nothing about you is kept.");
            return;
        };
        let text = std::fs::read_to_string(path).unwrap_or_default();
        screen.say(&if text.is_empty() {
            "I remember nothing about you yet. Say \"remember that\" and a fact, and I will keep it.".to_owned()
        } else {
            format!("{}\n\nThis is the file `{}`. You can edit it. `/forget` deletes it.", text.trim(), path.display())
        });
    }

    fn start_quiz(&self, topic: &str, talk: &mut Conversation, screen: &mut Screen) {
        let all = gp_sim::catalog();
        let learner = self.learner();
        let open = |id: &str| all.iter().find(|s| s.id == id && s.challenge.is_some());
        let fresh = |s: &&SceneSpec| {
            learner.quizzes.get(&s.id) != Some(&true) && talk.quiz.as_ref().is_none_or(|q| q.scene != s.id)
        };
        let on_topic: Vec<&SceneSpec> = if topic.is_empty() {
            all.iter().filter(|s| s.challenge.is_some()).collect()
        } else {
            let found =
                self.tools.knowledge().search(&Query { text: topic, scene: None, limit: 20, max_chars: 40_000 });
            let mut ids: Vec<&SceneSpec> = found.iter().filter_map(|p| open(p.id.strip_prefix("scene:")?)).collect();
            // A theorem about the topic leads to the scenes that draw it.
            for p in &found {
                let name = p.id.strip_prefix("decl:").unwrap_or("?");
                ids.extend(all.iter().filter(|s| s.challenge.is_some() && s.lean.iter().any(|l| l.name == name)));
            }
            ids
        };
        let Some(s) = on_topic.iter().find(|s| fresh(s)).or(on_topic.first()) else {
            screen.say(&format!(
                "No simulation here has a question about \"{topic}\". Try `/quiz` alone, or ask me about it."
            ));
            return;
        };
        let Some(c) = &s.challenge else { return };
        let mut t = format!("**{}**\n\n{}\n\n{}\n", s.title, s.idea, c.ask);
        for (k, o) in c.options.iter().enumerate() {
            let _ = write!(t, "\n- **{}** {}", letter(k), o.text);
        }
        t += "\n\nAnswer with a letter. The simulator decides, not I.";
        screen.say(&t);
        talk.quiz = Some(Quiz { scene: s.id.clone() });
    }

    /// Returns false when the message is not a choice, and then the model answers it.
    fn judge(&self, text: &str, talk: &mut Conversation, screen: &mut Screen) -> bool {
        let Some(s) = talk.quiz.as_ref().and_then(|q| gp_sim::catalog().into_iter().find(|s| s.id == q.scene)) else {
            talk.quiz = None;
            return false;
        };
        let Some(c) = &s.challenge else { return false };
        let Some(pick) = choice(text, c.options.iter().map(|o| o.text.as_str())) else { return false };
        let v = match gp_sim::judge(gp_sim::Source::Id(&s.id), c) {
            Ok(v) => v,
            Err(e) => {
                screen.say(&format!("The simulator could not answer: {e}"));
                return true;
            }
        };
        let right = pick == v.right;
        let show = gp_sim::calc::show;
        let mut t = if right {
            "**Right.**".to_owned()
        } else {
            format!("**Not this time.** The answer is {}: {}", letter(v.right), c.options[v.right].text)
        };
        let _ = write!(
            t,
            "\n\nThe simulator ran both settings. {} went from {} to {} {}. {}",
            c.reading,
            show(v.before),
            show(v.after),
            v.unit,
            c.why
        );
        let links = screen.host.links();
        if let Some(l) = s.lean.first() {
            let found = self.tools.knowledge().library().find(&l.name).filter(|_| links);
            let law = found.map_or_else(
                || format!("`{}`", l.name),
                |(dir, e, d)| format!("[`{}`]({})", l.name, check::link(&dir.join(&e.path), d.line)),
            );
            let _ = write!(t, "\n\nThe law behind it is {law}.");
        }
        if links {
            let _ = write!(t, " [See it on the stage]({}{}).", check::SCENE, s.id);
        }
        t += "\n\nAsk me why, or send `/quiz` for the next one.";
        screen.say(&t);
        self.learn(|l| {
            l.quizzes.insert(s.id.clone(), right);
        });
        talk.quiz = None;
        true
    }

    fn author_scene(
        &self,
        chat: &dyn Chat,
        what: &str,
        cancel: &Cancel,
        screen: &mut Screen,
        out: &mut Answer,
    ) -> Result<(), Problem> {
        let found = self.tools.knowledge().search(&Query { text: what, scene: None, limit: 6, max_chars: 2000 });
        let mut prompt = format!("{what}\n\nLean declarations that you may cite:");
        for p in found.iter().filter_map(|p| p.id.strip_prefix("decl:")) {
            let _ = write!(prompt, "\n- {p}");
        }
        let writer = Writer::new(chat, cancel, screen, "Write the simulation");
        let done = gp_ai::author(&writer, &gp_ai::scene_system(), &prompt, DRAFTS, |file| {
            let r = self.tools.call("check_scene", json!({"file": file})).unwrap_or_else(|| Ok(Value::Null));
            writer.ended(r.as_ref().err());
            r
        });
        let screen = writer.end(out)?;
        let done = match done {
            Ok(d) => d,
            Err(e) => {
                screen.say(&format!("No draft passed the checks, so I saved nothing. {e:#}\n\nDescribe a simpler system, or name its equation of motion."));
                return Ok(());
            }
        };
        screen.say(&format!(
            "This simulation passed every check after {} draft(s): the laws hold at the defaults and at both ends of every slider.",
            done.rounds
        ));
        if screen.host.allow("Save this simulation in the folder `scenes` of the project") {
            match self.tools.call("save_scene", json!({"file": done.text})) {
                Some(Ok(v)) => {
                    let path = v["path"].as_str().unwrap_or("").to_owned();
                    screen.say(&format!("It is saved as `{path}`. Open the file, and the stage plays it."));
                    out.facts.push(Fact::Saved(path));
                    return Ok(());
                }
                Some(Err(e)) => screen.say(&format!("It could not be saved: {e:#}")),
                None => {}
            }
        }
        screen.say(&format!("```json\n{}\n```", done.text));
        Ok(())
    }

    fn author_proof(
        &self,
        chat: &dyn Chat,
        what: &str,
        cancel: &Cancel,
        screen: &mut Screen,
        out: &mut Answer,
    ) -> Result<(), Problem> {
        let prompt = format!("{what}\n\nModules you may import: none");
        let writer = Writer::new(chat, cancel, screen, "Write the proof");
        let done = gp_ai::author(&writer, gp_ai::LEAN_SYSTEM, &prompt, DRAFTS, |source| {
            let r = self.tools.call("check_lean", json!({"source": source})).unwrap_or_else(|| Ok(Value::Null));
            writer.ended(r.as_ref().err());
            r
        });
        let screen = writer.end(out)?;
        match done {
            Ok(d) => {
                let names: Vec<_> =
                    d.value["theorems"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                screen.say(&format!(
                    "The Lean kernel accepted this after {} draft(s). Read the statements, because the kernel checks the proof and not whether the claim is the one you meant.\n\n```lean\n{}\n```",
                    d.rounds, d.text
                ));
                out.facts.push(Fact::Checked(names.join(", ")));
            }
            Err(e) => screen.say(&format!("No draft passed the Lean kernel, so nothing here is proved. {e:#}\n\nA larger model proves more. You can choose one in the AI settings.")),
        }
        Ok(())
    }
}

/// Whether an answer gives a number that is not in the question, so that somebody had to work it out.
fn worked_out(ask: &str, answer: &str) -> bool {
    let numbers = |s: &str| -> Vec<String> {
        let parts = s.split(|c: char| !(c.is_ascii_digit() || c == '.'));
        parts.map(|n| n.trim_matches('.').to_owned()).filter(|n| !n.is_empty()).collect()
    };
    let given = numbers(ask);
    let trivial = ["0", "1", "2", "3", "4", "10"];
    !given.is_empty() && numbers(answer).iter().any(|n| !given.contains(n) && !trivial.contains(&n.as_str()))
}

fn letter(k: usize) -> char {
    char::from(b'A' + k as u8)
}

fn choice<'a>(text: &str, options: impl Iterator<Item = &'a str>) -> Option<usize> {
    let options: Vec<_> = options.collect();
    let t = text.trim().trim_end_matches(['.', ')', '!']).to_lowercase();
    if let Some(k) = options.iter().position(|o| o.trim_end_matches('.').eq_ignore_ascii_case(&t)) {
        return Some(k);
    }
    let t =
        ["option ", "answer ", "it is ", "i think ", "i say "].iter().fold(t.as_str(), |t, p| t.trim_start_matches(p));
    let mut c = t.chars();
    let k = (c.next()? as usize).checked_sub('a' as usize)?;
    (c.next().is_none() && k < options.len()).then_some(k)
}

fn add(a: Usage, b: Usage) -> Usage {
    Usage {
        input: a.input + b.input,
        cached: a.cached + b.cached,
        output: a.output + b.output,
        read_s: a.read_s + b.read_s,
        write_s: a.write_s + b.write_s,
    }
}

/// A model that writes a file. Each draft shows as a tool call, so that the learner sees the work go on.
struct Writer<'a, 'h> {
    chat: &'a dyn Chat,
    cancel: &'a Cancel,
    state: RefCell<State<'a, 'h>>,
    title: &'static str,
}

struct State<'a, 'h> {
    screen: &'a mut Screen<'h>,
    drafts: usize,
    usage: Usage,
    problem: Option<Problem>,
}

impl<'a, 'h> Writer<'a, 'h> {
    fn new(chat: &'a dyn Chat, cancel: &'a Cancel, screen: &'a mut Screen<'h>, title: &'static str) -> Self {
        let state = State { screen, drafts: 0, usage: Usage::default(), problem: None };
        Self { chat, cancel, state: RefCell::new(state), title }
    }

    fn ended(&self, error: Option<&anyhow::Error>) {
        let mut s = self.state.borrow_mut();
        let id = format!("draft-{}", s.drafts);
        let text = error.map_or_else(|| "It passed every check.".into(), |e| format!("{e:#}"));
        s.screen.host.on(Event::ToolEnded { id, ok: error.is_none(), text, place: None });
    }

    fn end(self, out: &mut Answer) -> Result<&'a mut Screen<'h>, Problem> {
        let s = self.state.into_inner();
        out.usage = add(out.usage, s.usage);
        out.steps += s.drafts;
        s.problem.map_or(Ok(s.screen), Err)
    }
}

impl Author for Writer<'_, '_> {
    fn answer(&self, system: &str, prompt: &str) -> anyhow::Result<String> {
        let mut s = self.state.borrow_mut();
        s.drafts += 1;
        let n = s.drafts;
        s.screen.host.on(Event::ToolStarted {
            id: format!("draft-{n}"),
            name: "write".into(),
            title: format!("{}, draft {n}", self.title),
            args: Value::Null,
        });
        let req = ChatRequest {
            messages: vec![Message::system(system), Message::user(prompt)],
            max_tokens: 3000,
            ..Default::default()
        };
        let reply = self.chat.chat(&req, self.cancel, &mut |d| match d {
            Delta::Reasoning(t) => s.screen.host.on(Event::Thinking(t)),
            Delta::Reading(a, b) => s.screen.host.on(Event::Reading(a, b)),
            Delta::Text(_) => {}
        });
        let reply = reply.and_then(|r| match r.stop {
            Stop::Cancelled => Err(Problem::new(Kind::Other, "Stopped.")),
            _ => Ok(r),
        });
        match reply {
            Ok(r) => {
                s.usage = add(s.usage, r.usage);
                Ok(r.message.text)
            }
            Err(p) => {
                s.screen.host.on(Event::ToolEnded {
                    id: format!("draft-{n}"),
                    ok: false,
                    text: p.message.clone(),
                    place: None,
                });
                let e = anyhow::anyhow!("{}", p.message);
                s.problem = Some(p);
                Err(e)
            }
        }
    }
}
