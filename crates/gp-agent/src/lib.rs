//! The assistant: one loop for every model, on this machine or in the cloud.
//!
//! The model chooses what to measure. The simulator, the calculator and the
//! library supply the numbers and the names, and [`gate`] refuses an answer
//! that has others. A small model gets more help: what fits the question is
//! looked up before it starts, and it sees few tools and short results.

pub mod gate;
mod quantities;
pub mod toolbox;

use gate::Fault;
use gp_ai::{Chat, Problem, problem};
use gp_local::{Cancel, ChatRequest, Delta, Message, Role, Stop, Thinking, ToolCall, Usage};
use gp_mcp::Tools;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How much the program around the model does. The product uses [`Help::Full`], and the others are for measurements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Help {
    /// The model alone.
    None,
    /// Every tool, and nothing else.
    Tools,
    /// Evidence, tools that fit the model, repair of calls, and the gate.
    Full,
}

/// What happens while an answer is made.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The model reads: tokens read, and tokens in all.
    Reading(usize, usize),
    Reasoning(String),
    Call(ToolCall),
    Result {
        id: String,
        ok: bool,
        text: String,
    },
    /// The gate sent the answer back.
    Refused(Vec<Fault>),
}

/// Something that an answer rests on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ground {
    /// `run_scene`, `calculate` or another tool.
    pub tool: String,
    /// What was run, in a form that people can read and repeat.
    pub what: String,
}

#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub text: String,
    pub grounds: Vec<Ground>,
    /// What the gate still found when the model had no more tries.
    pub faults: Vec<Fault>,
    pub steps: usize,
    pub usage: Usage,
    pub cancelled: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub thinking: Thinking,
    pub steps: usize,
    pub answer_tokens: usize,
}

pub struct Assistant {
    pub tools: Arc<Tools>,
}

const ALONE: &str = "You are a physics tutor. Explain briefly, with units.";

const LARGE: &str = "You are the assistant of GrandPhysics, an IDE for learning physics with simulations and the Lean library PhysLib. \
Explain briefly and in plain words, with units. Numbers come from run_scene, sweep or calculate, and names of theorems from find_knowledge. \
Say what was measured, what is proved in Lean, and what is only your own explanation. If the tools cannot answer, say so.";

const SMALL: &str = "You are a physics tutor. Before each question come notes that a program looked up and worked out. \
Their numbers are right. Pick the note that fits the question and answer with its result and unit, in one to three short sentences.";

/// How often the gate sends an answer back.
const REFUSALS: usize = 2;

impl Assistant {
    pub fn new(tools: Arc<Tools>) -> Self {
        Self { tools }
    }

    /// Answers the last question. `history` holds the conversation so far and grows by this turn.
    #[allow(clippy::too_many_arguments)]
    pub fn answer(
        &self,
        chat: &dyn Chat,
        help: Help,
        limits: Limits,
        history: &mut Vec<Message>,
        question: &str,
        scene: Option<&str>,
        cancel: &Cancel,
        on: &mut dyn FnMut(Event),
    ) -> problem::Result<Answer> {
        let small = chat.is_small();
        let guided = small && help == Help::Full;
        let specs = match help {
            _ if !chat.uses_tools() => vec![],
            Help::None => vec![],
            Help::Full if small => toolbox::few(),
            _ => toolbox::all(),
        };
        if history.is_empty() {
            let system = match (specs.is_empty(), small) {
                (true, _) => ALONE,
                (_, true) if guided => SMALL,
                _ => LARGE,
            };
            history.push(Message::system(system));
        }
        let mut known: Vec<f64> = gp_sim::dsl::CONSTANTS.iter().map(|c| c.1).collect();
        let mut learn = |text: &str| known.extend(gate::numbers(text).into_iter().map(|n| n.1));
        // Numbers that were measured or worked out, apart from the ones that the question gives.
        let given: Vec<f64> = gate::numbers(question).into_iter().map(|n| n.1).collect();
        let mut results: Vec<f64> = vec![];
        let mut asked = question.to_owned();
        let mut out = Answer::default();
        let mut specs = specs;
        // What the program itself can say when the model fails.
        let mut worked = None;
        if guided && quantities::wants(question) == quantities::Wants::Name {
            let found = toolbox::named(&self.tools, question, scene, 6);
            if !found.is_empty() {
                return self.choose(chat, history, question, &found, cancel, on);
            }
        }
        if guided {
            let notes = toolbox::evidence(&self.tools, question, scene);
            if !notes.is_empty() {
                out.grounds.extend(notes.iter().filter_map(|n| n.ground.clone()));
                // A small model that holds the result and sees tools calls them anyway, and wrongly. This was the
                // main cause of wrong answers, so tools come only when nothing could be worked out.
                let wants = quantities::wants(question);
                let solved =
                    !out.grounds.is_empty() || matches!(wants, quantities::Wants::Name | quantities::Wants::Words);
                if solved {
                    specs.clear();
                }
                worked = notes.iter().find(|n| n.ground.is_some()).map(|n| n.text.clone());
                let notes: String = notes.into_iter().map(|n| format!("- {}\n", n.text)).collect();
                results.extend(gate::numbers(&notes).into_iter().map(|n| n.1));
                asked = format!("Notes:\n{notes}\nQuestion: {question}");
            }
        }
        learn(&asked);
        for m in history.iter().filter(|m| matches!(m.role, Role::User | Role::Tool)) {
            learn(&m.text);
        }
        history.push(Message::user(asked.clone()));
        let mut refusals = 0;
        let mut done: Vec<(String, String)> = vec![];
        loop {
            out.steps += 1;
            // What is already worked out needs no long thought.
            let thinking =
                if guided && !out.grounds.is_empty() && specs.is_empty() { Thinking::Quick } else { limits.thinking };
            let req = ChatRequest {
                messages: history.clone(),
                tools: specs.clone(),
                thinking,
                reasoning_limit: None,
                max_tokens: limits.answer_tokens,
            };
            let reply = chat.chat(&req, cancel, &mut |d| match d {
                Delta::Reading(a, b) => on(Event::Reading(a, b)),
                Delta::Reasoning(t) => on(Event::Reasoning(t)),
                // The text is shown after the gate has seen it.
                Delta::Text(_) => {}
            })?;
            add(&mut out.usage, &reply.usage);
            let message = reply.message;
            out.text.clone_from(&message.text);
            if reply.stop == Stop::Cancelled {
                out.cancelled = true;
                history.push(message);
                return Ok(out);
            }
            let calls = message.calls.clone();
            history.push(message);
            if !calls.is_empty() {
                let last = out.steps >= limits.steps;
                for call in &calls {
                    on(Event::Call(call.clone()));
                    let key = format!("{} {}", call.name, call.args);
                    let before = done.iter().find(|(k, _)| *k == key).map(|(_, text)| text.clone());
                    let (ok, mut text) = match before {
                        Some(text) if help == Help::Full => {
                            (true, format!("{text}\nYou already made this call. Use the result and answer."))
                        }
                        _ => {
                            let r = toolbox::run(&self.tools, call, guided);
                            if r.ok {
                                out.grounds.push(Ground { tool: call.name.clone(), what: what(call) });
                            }
                            done.push((key, r.text.clone()));
                            (r.ok, r.text)
                        }
                    };
                    let new: Vec<f64> = gate::numbers(&text).into_iter().map(|n| n.1).collect();
                    known.extend(&new);
                    results.extend(new);
                    on(Event::Result { id: call.id.clone(), ok, text: text.clone() });
                    if last {
                        text += "\nThis was the last call. Answer now with what you have.";
                    }
                    history.push(Message::tool(call, text));
                }
                if out.steps > limits.steps {
                    return Err(Problem::new(
                        gp_ai::Kind::Other,
                        format!("The model used {} steps and did not come to an answer.", out.steps),
                    ));
                }
                continue;
            }
            out.faults = match help {
                Help::Full if guided || !specs.is_empty() => {
                    let mut f = self.faults(&out.text, &known);
                    if guided && f.is_empty() {
                        results.retain(|r| !given.contains(r));
                        let named = || gate::names(&out.text).iter().next().is_some();
                        match quantities::wants(question) {
                            quantities::Wants::Number if !gate::has_result(&out.text, &results) => {
                                f.push(Fault::NoResult)
                            }
                            quantities::Wants::Name if !named() => f.push(Fault::NoName),
                            _ => {}
                        }
                    }
                    f
                }
                _ => vec![],
            };
            if out.faults.is_empty() || refusals == REFUSALS || out.steps >= limits.steps {
                if let Some(note) = worked.filter(|_| !out.faults.is_empty()) {
                    // The number is known, and only the words of the model are wrong. So they go, and the number stays.
                    out.text =
                        format!("The model did not explain this well. Here is what was worked out for it. {note}");
                    out.faults.clear();
                    history.last_mut().expect("the answer").text.clone_from(&out.text);
                }
                return Ok(out);
            }
            refusals += 1;
            on(Event::Refused(out.faults.clone()));
            let message = gate::feedback(&out.faults, !specs.is_empty());
            if guided && specs.is_empty() {
                // A small model repeats and defends what it wrote before, so the refused answer goes, and the
                // question comes again with what to mind.
                history.pop();
                let q = history.last_mut().expect("the question stands before the answer");
                q.text = format!("{asked}\n\n{message}");
            } else {
                history.push(Message::user(message));
            }
        }
    }

    /// Lets a small model point at a declaration. It reads a list well, and copies a long name badly.
    fn choose(
        &self,
        chat: &dyn Chat,
        history: &mut Vec<Message>,
        question: &str,
        found: &[(String, String)],
        cancel: &Cancel,
        on: &mut dyn FnMut(Event),
    ) -> problem::Result<Answer> {
        let list: String = found.iter().zip(1..).map(|((n, t), i)| format!("{i}. {n}: {t}\n")).collect();
        let ask = format!(
            "{list}\nQuestion: {question}\n\nWhich of these {} answers the question? Write only its number, or 0 if none does.",
            found.len()
        );
        let req = ChatRequest {
            messages: vec![
                Message::system("You match questions to theorems of a physics library."),
                Message::user(ask),
            ],
            tools: vec![],
            thinking: Thinking::Quick,
            reasoning_limit: None,
            max_tokens: 12,
        };
        let reply = chat.chat(&req, cancel, &mut |d| {
            if let Delta::Reading(a, b) = d {
                on(Event::Reading(a, b));
            }
        })?;
        let mut out = Answer { steps: 1, cancelled: reply.stop == Stop::Cancelled, ..Answer::default() };
        add(&mut out.usage, &reply.usage);
        let n = gate::numbers(&reply.message.text).first().map_or(0, |n| n.1 as usize);
        out.text = match n.checked_sub(1).and_then(|i| found.get(i)) {
            Some((name, text)) => {
                out.grounds.push(Ground { tool: "read_declaration".into(), what: name.clone() });
                format!("The library has `{name}`. {text}")
            }
            None => {
                let near: Vec<_> = found.iter().take(3).map(|(n, _)| format!("`{n}`")).collect();
                format!("I found no declaration that answers this. The nearest ones are {}.", near.join(", "))
            }
        };
        history.push(Message::user(question.to_owned()));
        history.push(Message { text: out.text.clone(), ..reply.message });
        Ok(out)
    }

    fn faults(&self, text: &str, known: &[f64]) -> Vec<Fault> {
        let library = self.tools.knowledge().library();
        // A project without a library cannot judge names.
        gate::check(text, known, |n| library.is_empty() || library.find(n).is_some())
    }
}

fn add(a: &mut Usage, b: &Usage) {
    a.input += b.input;
    a.cached += b.cached;
    a.output += b.output;
    a.read_s += b.read_s;
    a.write_s += b.write_s;
}

/// A call in words.
pub fn what(c: &ToolCall) -> String {
    let text = |k: &str| c.args[k].as_str().unwrap_or("").to_owned();
    match c.name.as_str() {
        "calculate" => toolbox::repair_formula(&text("formula")),
        "run_scene" | "sweep" | "judge_challenge" => {
            let set = c.args["params"].as_object().into_iter().flatten().map(|(k, v)| format!("{k} = {v}"));
            let set: Vec<_> = set.collect();
            let scene = text("scene");
            if set.is_empty() { scene } else { format!("{scene} with {}", set.join(", ")) }
        }
        "find_knowledge" => text("question"),
        "read_declaration" => text("name"),
        _ => c.args.to_string(),
    }
}
