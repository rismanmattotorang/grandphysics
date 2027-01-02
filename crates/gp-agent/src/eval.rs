//! Physics questions with known answers, and the grading of what a model says to them.

use crate::agent::{Agent, Answer, Ask, Event, Host};
use crate::check;
use crate::memory::Conversation;
use gp_ai::{Chat, Problem, Settings};
use gp_local::{Cancel, Usage};
use gp_scene::Params;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    /// A number that one formula gives.
    Number,
    /// An idea, as a choice between common answers.
    Choice,
    /// A reading of a simulation in this program.
    Simulation,
    /// A declaration of the library.
    Library,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub scene: String,
    pub params: Params,
    pub t: f64,
    pub reading: String,
    /// The question asks for a percentage, and the simulation gives a fraction.
    #[serde(default)]
    pub percent: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub id: String,
    /// `dev` for tuning the harness, `test` for the report.
    pub split: String,
    pub kind: Topic,
    pub question: String,
    /// A formula for the calculator.
    pub value: Option<String>,
    pub tolerance: Option<f64>,
    pub choice: Option<char>,
    /// Without letters to choose from: words that a right answer has, and words that it has not, separated by `|`.
    pub right: Option<String>,
    pub wrong: Option<String>,
    pub run: Option<Run>,
    /// Any of these names is right.
    #[serde(default)]
    pub names: Vec<String>,
}

pub fn questions() -> Vec<Question> {
    serde_json::from_str(include_str!("../eval/questions.json")).expect("the question file is valid")
}

impl Question {
    /// The number that is right.
    pub fn number(&self) -> Option<f64> {
        if let Some(f) = &self.value {
            return gp_sim::calc::calculate(f).ok();
        }
        let r = self.run.as_ref()?;
        let s = gp_sim::sample(gp_sim::Source::Id(&r.scene), &r.params, r.t).ok()?;
        s.readouts.iter().find(|x| x.label == r.reading).map(|x| if r.percent { 100.0 * x.value } else { x.value })
    }

    fn prompt(&self) -> String {
        let last = match self.kind {
            Topic::Choice if self.choice.is_some() => "the letter",
            Topic::Choice => "one word",
            Topic::Library => "the name",
            _ => "the number",
        };
        format!("{} End with a line that says \"Answer:\" and {last}.", self.question)
    }

    pub fn grade(&self, text: &str) -> bool {
        let low = text.to_lowercase();
        let tail = low.rfind("answer:").map_or("", |i| text.get(i + 7..).unwrap_or(""));
        // A model that forgets the last line is judged by the end of its answer.
        let line = tail.trim_start_matches(['*', ' ', '\n']).lines().next().unwrap_or("");
        let end = if line.trim().is_empty() { text.trim().lines().last().unwrap_or("") } else { line };
        match self.kind {
            Topic::Library => self.names.iter().any(|n| end.contains(n.as_str())),
            Topic::Choice if self.choice.is_none() => {
                let end = end.to_lowercase();
                let words: Vec<&str> = end.split(|c: char| !c.is_alphanumeric()).collect();
                let has = |list: &Option<String>| {
                    list.iter().flat_map(|l| l.split('|')).any(|w| words.iter().any(|x| x.starts_with(w)))
                };
                has(&self.right) && !has(&self.wrong)
            }
            Topic::Choice => {
                let first = |s: &str| s.trim_start_matches(|c: char| !c.is_alphanumeric()).chars().next();
                // "The answer is (C) ..." leaves no doubt either.
                let said =
                    ["answer is (", "answer is **("].iter().find_map(|m| low.rfind(m).map(|i| &low[i + m.len()..]));
                let c = if line.trim().is_empty() && said.is_some() { said.and_then(first) } else { first(end) };
                c.map(|c| c.to_ascii_uppercase()) == self.choice && (said.is_some() || end.trim().len() < 90)
            }
            Topic::Number | Topic::Simulation => {
                let (Some(want), Some(t)) = (self.number(), self.tolerance) else { return false };
                let end = end.rsplit(['=', '≈']).next().unwrap_or(end);
                let from = end.find(|c: char| c.is_ascii_digit() || matches!(c, '-' | '−')).unwrap_or(0);
                check::number(&end[from..]).is_some_and(|(v, last)| {
                    (v - want).abs() <= (t * want.abs()).max(0.5 * last.min(0.05 * want.abs()))
                })
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub kind: Topic,
    pub right: bool,
    pub seconds: f64,
    pub steps: usize,
    pub usage: Usage,
    /// Each call and its result, in turn.
    pub tools: Vec<String>,
    pub answer: String,
}

/// Writes down what the tools were asked and what they said.
#[derive(Default)]
struct Notebook(Vec<String>);

impl Host for Notebook {
    fn on(&mut self, e: Event) {
        match e {
            Event::ToolStarted { id, .. } | Event::ToolEnded { id, .. } if id == crate::agent::LOOK => {}
            Event::ToolStarted { name, args, .. } => self.0.push(format!("{name} {args}")),
            Event::ToolEnded { text, .. } => self.0.push(crate::tools::clip(&text, 400)),
            _ => {}
        }
    }
}

/// What the program tells a small model before the model reads the question, and whether it has the right answer.
pub fn prepared(agent: &Agent, q: &Question) -> Option<(bool, String)> {
    let prompt = q.prompt();
    let named = crate::notes::named(&agent.tools, &prompt, None, 6);
    if !named.is_empty() {
        let list: Vec<_> = named.iter().map(|n| format!("{}: {}", n.name, n.text)).collect();
        return Some((named.iter().any(|n| q.names.contains(&n.name)), list.join("\n")));
    }
    let results = crate::notes::results(&agent.tools, &prompt, None);
    let first = results.first()?;
    let right = first.answer.as_ref().is_some_and(|a| q.grade(&format!("Answer: {a}")));
    Some((right, results.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join("\n")))
}

/// Asks one question in a fresh conversation.
pub fn ask(agent: &Agent, chat: &dyn Chat, settings: &Settings, q: &Question) -> Result<Row, Problem> {
    let mut talk = Conversation::new("eval".into(), ".".into());
    let mut notes = Notebook::default();
    let start = Instant::now();
    let prompt = q.prompt();
    let ask = Ask { text: &prompt, scene: None, attached: "" };
    let a: Answer = agent.respond(chat, &|| None, settings, &mut talk, &ask, &Cancel::default(), &mut notes)?;
    Ok(Row {
        id: q.id.clone(),
        kind: q.kind,
        right: q.grade(&a.last),
        seconds: start.elapsed().as_secs_f64(),
        steps: a.steps,
        usage: a.usage,
        tools: notes.0,
        answer: a.text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_question_has_an_answer() {
        let all = questions();
        assert!(all.len() >= 40);
        for q in &all {
            match q.kind {
                Topic::Number | Topic::Simulation => assert!(q.number().is_some_and(f64::is_finite), "{}", q.id),
                Topic::Choice if q.choice.is_none() => {
                    assert!(q.right.is_some() && q.wrong.is_some() && !q.grade("Answer: both"), "{}", q.id);
                }
                Topic::Choice => assert!(q.choice.is_some_and(|c| q.question.contains(&format!("({c})"))), "{}", q.id),
                Topic::Library => assert!(!q.names.is_empty(), "{}", q.id),
            }
        }
        // Simulations and formulas must agree where both can answer.
        let get = |id: &str| all.iter().find(|q| q.id == id).unwrap().number().unwrap();
        assert!(
            (get("s2") - 9.0).abs() < 1e-6
                && (get("s4") - 1.5f64.powf(1.5) * std::f64::consts::TAU / 39.5f64.sqrt()).abs() < 0.01
        );
    }

    #[test]
    fn grading() {
        let all = questions();
        let q = |id: &str| all.iter().find(|q| q.id == id).unwrap();
        for (id, text, right) in [
            ("n1", "So it is large.\nAnswer: 375000 J", true),
            ("n1", "**Answer:** 3.75 × 10^5 J", true),
            ("n1", "Answer: 375,000", true),
            ("n1", "Answer: 300 kJ", false),
            ("n1", "Answer: 375000\n\nThis follows from E = 3.", true),
            ("n2", "Answer: T ≈ 7.8 s", true),
            ("n14", "Answer: −1.51 eV", true),
            ("n14", "Answer: 1.51 eV", false),
            ("c1", "Answer: (C) both land together", true),
            ("c1", "Answer: A", false),
            ("c1", "The answer is (C) together.\n\nGravity gives both the same acceleration.", true),
            ("c1", "The answer is (A) the heavy one.\n\nIt is heavier.", false),
            ("c1", "**Answer:** **C**", true),
            ("l2", "Answer: `PlasmaSpecies.debyeLength_chargeConjugate`", true),
            ("l2", "`PlasmaSpecies.debyeLength_chargeConjugate` fits.\nAnswer: Debye", false),
        ] {
            assert_eq!(q(id).grade(text), right, "{id}: {text}");
        }
    }
}
