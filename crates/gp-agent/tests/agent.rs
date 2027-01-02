//! The harness against models that follow a script.

use gp_agent::{Agent, Ask, Conversation, Event, Host};
use gp_ai::{Chat, Kind, Problem, Settings};
use gp_local::{Cancel, ChatRequest, Delta, Message, Reply, Role, Stop, ToolCall, Usage};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

type Step = Result<Message, Problem>;

#[derive(Clone)]
struct Script {
    steps: Arc<Mutex<VecDeque<Step>>>,
    asked: Arc<Mutex<Vec<ChatRequest>>>,
    small: bool,
    name: &'static str,
}

impl Script {
    fn new(small: bool, steps: Vec<Step>) -> Self {
        Self { steps: Arc::new(Mutex::new(steps.into())), asked: Arc::default(), small, name: "Script" }
    }
    fn asked(&self, i: usize) -> ChatRequest {
        self.asked.lock().unwrap()[i].clone()
    }
}

impl Chat for Script {
    fn chat(&self, req: &ChatRequest, _: &Cancel, on: &mut dyn FnMut(Delta)) -> Result<Reply, Problem> {
        self.asked.lock().unwrap().push(req.clone());
        let message = self.steps.lock().unwrap().pop_front().expect("the script has ended")?;
        on(Delta::Text(message.text.clone()));
        let stop = if message.calls.is_empty() { Stop::Done } else { Stop::Tools };
        Ok(Reply { message, stop, usage: Usage { output: 1, ..Default::default() } })
    }
    fn name(&self) -> String {
        self.name.into()
    }
    fn is_small(&self) -> bool {
        self.small
    }
    fn context(&self) -> usize {
        8192
    }
}

fn say(t: &str) -> Step {
    Ok(Message::assistant(t))
}

fn call(name: &str, args: Value) -> Step {
    let mut m = Message::assistant("");
    m.calls.push(ToolCall { id: format!("c{}", args.to_string().len()), name: name.into(), args });
    Ok(m)
}

#[derive(Default)]
struct Window {
    events: Vec<Event>,
    yes: bool,
}

impl Host for Window {
    fn on(&mut self, e: Event) {
        self.events.push(e);
    }
    fn allow(&mut self, _: &str) -> bool {
        self.yes
    }
}

fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gp-agent-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Room {
    agent: Agent,
    talk: Conversation,
    window: Window,
    settings: Settings,
}

impl Room {
    fn new(name: &str) -> Self {
        let root = root(name);
        let mut agent = Agent::new(root.clone());
        agent.learner = Some(root.join("learner.md"));
        Self {
            agent,
            talk: Conversation::new("t".into(), root),
            window: Window::default(),
            settings: Settings::default(),
        }
    }
    fn ask(&mut self, chat: &Script, text: &str) -> Result<gp_agent::Answer, Problem> {
        self.ask_with(chat, text, None, &|| None)
    }
    fn ask_with(
        &mut self,
        chat: &Script,
        text: &str,
        scene: Option<&str>,
        other: &dyn Fn() -> Option<Box<dyn Chat>>,
    ) -> Result<gp_agent::Answer, Problem> {
        let ask = Ask { text, scene, attached: "" };
        self.agent.respond(chat, other, &self.settings, &mut self.talk, &ask, &Cancel::default(), &mut self.window)
    }
}

#[test]
fn a_question_goes_through_a_tool_to_an_answer_with_grounds() {
    let mut r = Room::new("tool");
    r.agent.parts.results = false;
    let chat = Script::new(
        true,
        vec![call("calculate", json!({"formula": "2*pi*sqrt(2/9.81)"})), say("The period is $T \\approx 2.84$ s.")],
    );
    let a = r.ask(&chat, "What is the period of a pendulum of 2 m?").unwrap();
    assert!(a.text.starts_with("The period is T ≈ 2.84 s."), "{}", a.text);
    assert!(a.text.contains("**Calculated:** `2*pi*sqrt(2/9.81)` = 2.83701"), "{}", a.text);
    assert_eq!(a.steps, 1);
    let first = chat.asked(0);
    assert_eq!(first.tools.len(), 5);
    let user = &first.messages[1].text;
    assert!(user.starts_with("Notes") && user.contains("Simulation \"simple-pendulum\""), "{user}");
    assert!(user.ends_with("Question: What is the period of a pendulum of 2 m?"));
    assert_eq!(chat.asked(1).messages.last().unwrap().text, "2.83701");
    assert!(matches!(&r.window.events[..], [.., Event::ToolEnded { ok: true, .. }, _, _] | [.., Event::Text(_)]));
    // The system text and the tools never change, so a local model reads them once.
    r.ask(&Script { steps: Arc::new(Mutex::new([say("Yes.")].into())), ..chat.clone() }, "And on the Moon?").unwrap();
    let second = chat.asked(2);
    assert_eq!((&second.messages[0], &second.tools), (&first.messages[0], &first.tools));
    assert!(second.messages.last().unwrap().text.contains("simple-pendulum"), "a short question keeps its subject");
}

#[test]
fn a_small_model_explains_what_the_program_worked_out() {
    let q = "What is the period of a pendulum of 2 m?";
    let mut r = Room::new("worked");
    let chat = Script::new(true, vec![say("It takes 3.9 s."), say("The pendulum needs 2.84 s for one swing.")]);
    let a = r.ask(&chat, q).unwrap();
    // The learner never sees the number that the model made up.
    assert!(a.text.starts_with("The pendulum needs 2.84 s") && !a.text.contains("3.9"), "{}", a.text);
    assert!(a.text.contains("**Calculated:**") || a.text.contains("**Simulated:**"), "{}", a.text);
    let asked = chat.asked(0);
    assert!(asked.tools.is_empty() && asked.messages[1].text.contains("the result is 2.8"), "{:?}", asked.messages);
    // When the model never gets it right, its words go and the number stays.
    let chat = Script::new(true, (0..3).map(|i| say(&format!("It takes {}.7 s.", i + 5))).collect());
    let a = r.ask(&chat, q).unwrap();
    assert!(a.text.contains("what the program worked out") && a.text.contains("Answer: 2.8"), "{}", a.text);
    // A large model decides for itself.
    let chat = Script::new(false, vec![say("About 2.84 s.")]);
    r.ask(&chat, q).unwrap();
    assert!(!chat.asked(0).tools.is_empty());
}

#[test]
fn a_wrong_number_is_corrected_in_front_of_the_learner() {
    let mut r = Room::new("repair");
    let chat = Script::new(true, vec![say("The energy is 3 * 4 = 13 J."), say("The energy is 3 * 4 = 12 J.")]);
    let a = r.ask(&chat, "What is the energy of this spring at rest?").unwrap();
    assert!(a.text.contains("3 * 4 is 12, not 13") && a.last.ends_with("12 J."), "{}", a.text);
    assert!(chat.asked(1).messages.last().unwrap().text.contains("3 * 4 is 12"));
    let texts: Vec<_> = r.talk.messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts.len(), 2, "the wrong draft does not stay in the conversation: {texts:?}");
}

#[test]
fn a_formula_in_the_answer_that_holds_needs_no_second_round() {
    let mut r = Room::new("shown");
    let chat = Script::new(true, vec![say("The pressure is\n\nP = 2 * 8.314 * 300 / 0.05 = 99768 Pa.")]);
    let a = r.ask(&chat, "Two moles fill 0.05 m³ at 300 K. What is the pressure?").unwrap();
    assert!(a.text.contains("**Calculated:** `2 * 8.314 * 300 / 0.05` = 99768"), "{}", a.text);
}

#[test]
fn a_model_that_goes_in_circles_is_stopped() {
    let mut r = Room::new("circle");
    let same = || call("calculate", json!({"formula": "1+1"}));
    let chat = Script::new(true, (0..20).map(|_| same()).collect());
    let a = r.ask(&chat, "What is the energy of a photon?").unwrap();
    assert!(a.steps <= 10, "{}", a.steps);
    assert!(a.text.contains("without reaching an answer"), "{}", a.text);
    let chat = Script::new(true, vec![same(), same(), say("It is 2.")]);
    assert!(r.ask(&chat, "What is the energy of a photon?").unwrap().text.starts_with("It is 2."));
    assert!(chat.asked(2).messages.last().unwrap().text.starts_with("You already have"));
}

#[test]
fn an_answer_counts_when_the_model_asks_again_for_what_it_has() {
    let mut r = Room::new("again");
    let args = json!({"formula": "1+1"});
    let mut done = call("calculate", args.clone()).unwrap();
    done.text = format!("The answer is 2. {}", "One and one make two, and this is how we count them. ".repeat(4));
    let chat = Script::new(true, vec![call("calculate", args), Ok(done)]);
    let a = r.ask(&chat, "What is the energy of a photon?").unwrap();
    assert!(a.last.starts_with("The answer is 2.") && !a.text.contains("without reaching"), "{}", a.text);
    assert!(r.talk.messages.last().unwrap().calls.is_empty());
}

#[test]
fn the_step_limit_of_the_settings_holds() {
    let mut r = Room::new("limit");
    r.settings.limits.steps = 2;
    let n = |i: usize| call("calculate", json!({"formula": format!("{i}+1")}));
    let chat = Script::new(false, vec![n(1), n(2), say("Done.")]);
    r.ask(&chat, "What is the energy of a photon?").unwrap();
    assert!(chat.asked(2).messages.last().unwrap().text.contains("That was the last tool"));
    // A small model that does not listen loses its tools, and so it answers.
    let chat = Script::new(true, vec![n(3), n(4), n(5), say("Done without it.")]);
    let a = r.ask(&chat, "What is the energy of a photon?").unwrap();
    assert!(a.last == "Done without it." && !a.text.contains("without reaching"), "{}", a.text);
    assert!(!chat.asked(2).tools.is_empty() && chat.asked(3).tools.is_empty());
}

#[test]
fn a_local_model_steps_in_when_the_cloud_is_away() {
    let mut r = Room::new("away");
    let cloud = Script::new(false, vec![Err(Problem::new(Kind::Offline, "Claude cannot be reached."))]);
    let local = Script { name: "MiniCPM", ..Script::new(true, vec![say("Gravity.")]) };
    let other = local.clone();
    let a = r.ask_with(&cloud, "What pulls the apple down?", None, &move || Some(Box::new(other.clone()))).unwrap();
    assert!(a.text.contains("Claude cannot be reached. MiniCPM answers in its place."), "{}", a.text);
    assert_eq!((cloud.asked(0).tools.len() > 10, local.asked(0).tools.len()), (true, 5));
    // Without a stand-in the learner sees the problem, and the conversation stays as it was.
    let before = r.talk.messages.len();
    let cloud = Script::new(false, vec![Err(Problem::new(Kind::Offline, "away"))]);
    assert_eq!(r.ask(&cloud, "And now?").unwrap_err().kind, Kind::Offline);
    assert_eq!(r.talk.messages.len(), before);
}

#[test]
fn a_quiz_needs_no_model_and_the_simulator_decides() {
    let mut r = Room::new("quiz");
    let none = Script::new(true, vec![]);
    let a = r.ask(&none, "/quiz pendulum").unwrap();
    assert!(a.text.contains("**A**") && a.text.contains("The simulator decides"), "{}", a.text);
    let scene = r.talk.quiz.clone().unwrap().scene;
    // A question in between goes to the model, which must not give the answer away.
    let chat = Script::new(true, vec![say("Think about gravity.")]);
    r.ask(&chat, "Can I have a hint?").unwrap();
    assert!(chat.asked(0).messages.last().unwrap().text.contains("do not give the answer away"));
    let spec = gp_sim::catalog().into_iter().find(|s| s.id == scene).unwrap();
    let c = spec.challenge.unwrap();
    let right = gp_sim::judge(gp_sim::Source::Id(&scene), &c).unwrap().right;
    let a = r.ask(&none, &format!("{})", char::from(b'a' + right as u8))).unwrap();
    assert!(a.text.starts_with("**Right.**") && r.talk.quiz.is_none(), "{}", a.text);
    let a = r.ask(&none, "quiz me on pendulums.").unwrap();
    assert!(!a.text.is_empty());
    let text = r.ask(&none, "/memory").unwrap().text;
    assert!(text.contains(&format!("{scene}: right")), "{text}");
}

#[test]
fn memory_is_kept_shown_used_and_deleted() {
    let mut r = Room::new("memory");
    let none = Script::new(true, vec![]);
    r.ask(&none, "Remember that I prepare for an exam on waves").unwrap();
    let chat = Script::new(true, vec![say("Interference.")]);
    r.ask(&chat, "What happens when two waves meet?").unwrap();
    assert!(chat.asked(0).messages.last().unwrap().text.contains("I prepare for an exam on waves"));
    r.ask(&none, "/forget").unwrap();
    assert!(r.ask(&none, "/memory").unwrap().text.contains("nothing about you"));
    r.agent.learner = None;
    assert!(r.ask(&none, "Remember that I like tea").unwrap().text.contains("is off"));
}

#[test]
fn a_small_model_writes_a_scene_through_the_checks() {
    let mut r = Room::new("scene");
    let good = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples"))
        .unwrap()
        .flatten()
        .map(|f| f.path())
        .find(|p| p.to_string_lossy().ends_with(".gpscene.json"))
        .unwrap();
    // The library is not in this folder, so the file may cite nothing.
    let mut file: Value = serde_json::from_str(&std::fs::read_to_string(good).unwrap()).unwrap();
    file["lean"] = json!([]);
    for c in file["conserved"].as_array_mut().into_iter().flatten() {
        c.as_object_mut().unwrap().remove("lean");
    }
    let steps = || vec![say("```json\n{\"id\": 1}\n```"), say(&format!("```json\n{file}\n```"))];
    let chat = Script::new(true, steps());
    let a = r.ask(&chat, "Make a simulation of this system").unwrap();
    assert!(a.text.contains("after 2 draft(s)") && a.text.contains("```json"), "{}", a.text);
    assert!(!r.talk.cwd.join("scenes").exists(), "nothing is saved without a yes");
    r.window.yes = true;
    let a = r.ask(&Script::new(true, steps()), "/scene this system").unwrap();
    let id = file["id"].as_str().unwrap();
    assert!(a.text.contains("It is saved as"), "{}", a.text);
    assert!(r.talk.cwd.join(format!("scenes/{id}.gpscene.json")).exists());
    // A large model saves through its own tool, and the learner decides there too.
    r.window.yes = false;
    let chat = Script::new(false, vec![call("save_scene", json!({"file": "{}"})), say("Not saved.")]);
    r.ask(&chat, "/scene this system").unwrap();
    assert!(chat.asked(1).messages.last().unwrap().text.contains("does not want"));
    assert!(chat.asked(0).messages.last().unwrap().text.contains("scene_format"));
}

#[test]
fn the_open_scene_comes_first() {
    let mut r = Room::new("open");
    let chat = Script::new(true, vec![say("It slows.")]);
    r.ask_with(&chat, "What happens if I move this slider?", Some("plane-wave"), &|| None).unwrap();
    let asked = chat.asked(0);
    let user = &asked.messages.last().unwrap().text;
    assert!(user.contains("The learner has this open. Simulation \"plane-wave\""), "{user}");
    assert_eq!(asked.messages[0].role, Role::System);
}
