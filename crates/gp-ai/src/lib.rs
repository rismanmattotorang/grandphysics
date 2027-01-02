//! AI authors with a machine check between the model and the learner.
//!
//! A model's answer is never shown as is. A scene must pass the same parser
//! that opens every scene file, and a Lean file must pass the Lean kernel. When
//! a check fails its message goes back to the model, for a bounded number of
//! rounds.

mod gate;

#[cfg(feature = "providers")]
pub mod chat;
#[cfg(feature = "providers")]
mod claude;
#[cfg(feature = "providers")]
pub mod cloud;
#[cfg(feature = "providers")]
mod completions;
#[cfg(feature = "providers")]
mod http;
#[cfg(feature = "providers")]
pub mod keys;
#[cfg(feature = "providers")]
pub mod meter;
#[cfg(feature = "providers")]
pub mod problem;
#[cfg(feature = "providers")]
mod responses;
#[cfg(feature = "providers")]
pub mod settings;
#[cfg(all(test, feature = "providers"))]
mod wire_tests;

#[cfg(feature = "providers")]
pub use chat::{Chat, connect};
#[cfg(feature = "providers")]
pub use cloud::Provider;
pub use gate::{LeanGate, screen};
#[cfg(feature = "providers")]
pub use problem::{Kind, Problem};
#[cfg(feature = "providers")]
pub use settings::{Mode, Settings};

use anyhow::{Result, bail};

/// Turns one prompt into one answer.
pub trait Author {
    fn answer(&self, system: &str, prompt: &str) -> Result<String>;
}

#[cfg(feature = "providers")]
impl Author for Box<dyn Chat> {
    fn answer(&self, system: &str, prompt: &str) -> Result<String> {
        use gp_local::{Cancel, ChatRequest, Message, Stop};
        let req = ChatRequest {
            messages: vec![Message::system(system), Message::user(prompt)],
            max_tokens: 6_000,
            ..Default::default()
        };
        let reply = self.chat(&req, &Cancel::default(), &mut |_| {})?;
        if reply.stop == Stop::Length {
            bail!("the answer was cut off");
        }
        Ok(reply.message.text)
    }
}

#[derive(Debug)]
pub struct Accepted<T> {
    pub text: String,
    pub value: T,
    pub rounds: usize,
}

/// Asks, checks, and repairs until `check` accepts or `rounds` run out.
///
/// Every round is a fresh question that carries the previous draft and the
/// checker's message, so no provider-specific history has to be replayed.
pub fn author<T>(
    model: &dyn Author,
    system: &str,
    request: &str,
    rounds: usize,
    check: impl Fn(&str) -> Result<T>,
) -> Result<Accepted<T>> {
    let mut prompt = request.to_owned();
    let mut last = String::from("no round was allowed");
    for round in 1..=rounds {
        let text = fenced(&model.answer(system, &prompt)?).to_owned();
        match check(&text) {
            Ok(value) => return Ok(Accepted { text, value, rounds: round }),
            Err(e) => {
                last = format!("{e:#}");
                prompt = format!(
                    "{request}\n\nYour previous draft was rejected.\n\nDraft:\n{text}\n\nChecker message:\n{last}\n\nReturn a corrected complete file."
                );
            }
        }
    }
    bail!("no draft passed the check after {rounds} rounds; the last problem was: {last}")
}

/// The contents of the last fenced block, or the whole answer without one.
fn fenced(answer: &str) -> &str {
    let mut best = None;
    let mut rest = answer;
    while let Some(open) = rest.find("```") {
        let body = &rest[open + 3..];
        let Some(line) = body.find('\n') else { break };
        let Some(close) = body[line..].find("```") else { break };
        best = Some(&body[line + 1..line + close]);
        rest = &body[line + close + 3..];
    }
    best.unwrap_or(answer).trim()
}

/// Instructions for writing a `.gpscene.json` file.
pub fn scene_system() -> String {
    format!(
        "You write GrandPhysics scene files: animated physics for learners. Reply with one JSON file in a fenced block and nothing else.\n\
         Rules:\n\
         - Follow the field names of the example exactly. Unknown fields are rejected.\n\
         - Coordinates, rates and readouts are formulas over parameters, state variables, definitions and t. \
         Operators: + - * / ^. Functions: {}. There are no loops, conditionals or assignments.\n\
         - Integrate with `state` (init and rate) when the motion solves a differential equation.\n\
         - Put every quantity that must stay constant in `conserved`; the scene is refused when it drifts beyond its tolerance.\n\
         - `idea` is one plain sentence. Each `explore` line names a slider and what the learner will see.\n\
         - `challenge` is an optional question to answer before the run. It compares one readout at time `at` between two settings, \
         `from` and `to`. `compare` is \"ratio\" or \"difference\". Each option has a `range` of results, and the simulator's result must fall in exactly one.\n\
         - Cite Lean declarations in `lean` only when the request lists them. Never invent a name.\n\n\
         Example:\n```json\n{}\n```",
        gp_sim::dsl::FUNCTIONS,
        gp_sim::dsl::EXAMPLE
    )
}

pub const LEAN_SYSTEM: &str = "You write Lean 4 for physics learners. Reply with one complete Lean file in a fenced block and nothing else. \
Define the physical quantities first, then state and prove the laws. Every theorem must be fully proved: `sorry`, `axiom`, `native_decide`, \
metaprogramming and `#eval` are rejected before Lean runs. Give each declaration a one-sentence docstring in physical terms. \
Import only modules named in the request.";

/// Accepts a scene that parses, opens at its defaults, and obeys its own laws.
pub fn check_scene(json: &str) -> Result<gp_scene::SceneSpec> {
    let (spec, scene) = gp_sim::dsl::open(json, &Default::default()).map_err(anyhow::Error::msg)?;
    for c in scene.checks() {
        if !c.holds() {
            bail!("the law {:?} drifts by {:.3e}, more than its tolerance {:.3e}", c.law, c.residual, c.tolerance);
        }
    }
    if let Some(c) = &spec.challenge {
        gp_sim::judge(gp_sim::Source::File(json), c).map_err(|e| anyhow::anyhow!("the challenge: {e}"))?;
    }
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Script(RefCell<Vec<String>>, RefCell<Vec<String>>);

    impl Author for Script {
        fn answer(&self, _: &str, prompt: &str) -> Result<String> {
            self.1.borrow_mut().push(prompt.into());
            Ok(self.0.borrow_mut().remove(0))
        }
    }

    #[test]
    fn a_rejected_scene_is_repaired_with_the_checker_message() {
        let bad = gp_sim::dsl::EXAMPLE.replace("\"rate\": \"vx\"", "\"rate\": \"speed\"");
        let model = Script(
            RefCell::new(vec![
                format!("Here:\n```json\n{bad}\n```"),
                format!("```json\n{}\n```", gp_sim::dsl::EXAMPLE),
            ]),
            Default::default(),
        );
        let done = author(&model, &scene_system(), "a spring pendulum", 3, check_scene).unwrap();
        assert_eq!((done.rounds, done.value.id.as_str()), (2, "spring-pendulum"));
        assert!(model.1.borrow()[1].contains("speed"));
    }

    #[test]
    fn rounds_are_bounded() {
        let model = Script(RefCell::new(vec!["no".into(), "no".into()]), Default::default());
        let e = author(&model, "", "x", 2, check_scene).unwrap_err().to_string();
        assert!(e.contains("after 2 rounds"), "{e}");
    }

    #[test]
    fn a_scene_that_breaks_its_own_law_is_refused() {
        let bad = gp_sim::dsl::EXAMPLE.replace("0 - pull*px/r\"", "0 - pull*px/r - 0.5*vx\"");
        assert!(check_scene(&bad).unwrap_err().to_string().contains("drifts"));
    }

    #[test]
    fn fences() {
        assert_eq!(fenced("a\n```lean\nx\n```\nb"), "x");
        assert_eq!(fenced(" bare "), "bare");
        assert_eq!(fenced("```json\nunterminated"), "```json\nunterminated");
    }
}
