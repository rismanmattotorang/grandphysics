//! What the program works out for a small model before the model reads the question.
//!
//! A small model explains a result well and finds one badly. So the program fits the numbers of the question
//! into a formula or a simulation, and the model only has to explain.

use crate::quantities::{Wants, measured, wants, worked};
use crate::tools::{self, Fact, clip};
use gp_know::Query;
use gp_mcp::Tools;
use gp_scene::SceneSpec;
use serde_json::json;

/// A result that is ready, in words, and what it rests on.
#[derive(Debug)]
pub struct Note {
    pub text: String,
    pub facts: Vec<Fact>,
    /// The result alone, with its unit.
    pub answer: Option<String>,
}

/// Results for a question that wants a number. Empty when nothing fits it.
pub fn results(tools: &Tools, question: &str, scene: Option<&str>) -> Vec<Note> {
    let wants = wants(question);
    if !matches!(wants, Wants::Number | Wants::Factor) {
        return vec![];
    }
    // Who asks for a simulation wants its reading.
    let simulated = question.to_lowercase().contains("in the simulation");
    let formulas = if simulated { vec![] } else { worked(question, 3) };
    let best = formulas.iter().find_map(|n| Some((n.value?, n.used)));
    let mut out: Vec<Note> = formulas
        .into_iter()
        .filter(|n| !n.worked.is_empty())
        .map(|n| Note {
            text: n.text,
            answer: n.shown,
            facts: n.worked.into_iter().map(|(formula, value)| Fact::Computed { formula, value }).collect(),
        })
        .collect();
    if wants == Wants::Factor {
        return out;
    }
    let found = tools.knowledge().search(&Query { text: question, scene, limit: 20, max_chars: 20_000 });
    let catalog = gp_sim::catalog();
    let mut ids: Vec<&str> = scene.into_iter().collect();
    for id in found.iter().filter_map(|p| p.id.strip_prefix("scene:")) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let scenes = ids.into_iter().filter_map(|id| catalog.iter().find(|s| s.id == id));
    for s in scenes.take(3) {
        let Some(m) = measured(question, s) else { continue };
        let Some(ran) = run(tools, s, &m.params) else { continue };
        let note = |text: &str, ran: Fact| Note {
            text: format!("Simulation \"{}\". {text}", s.id),
            facts: vec![ran],
            answer: m.shown.clone(),
        };
        if m.exact {
            return vec![note(&m.text, ran)];
        }
        if let Some(((value, kind), used)) = best {
            // A formula and a simulation that say the same leave nothing to choose.
            if let Some(text) = m.agrees(value, kind) {
                out.truncate(1);
                out.push(note(&text, ran));
                return out;
            }
            // A simulation that leaves out a number of the question answers another one.
            if m.used < used {
                continue;
            }
        }
        out.push(note(&m.text, ran));
    }
    out
}

/// Runs the scene through the tool, which also checks its laws. A run that breaks a law is no ground.
fn run(tools: &Tools, s: &SceneSpec, params: &gp_scene::Params) -> Option<Fact> {
    let done = tools::call(tools, "run_scene", &json!({"scene": s.id, "params": params}), true).ok()?;
    done.fact.filter(|f| matches!(f, Fact::Ran { held: true, .. }))
}

/// A declaration of the library and what it says.
pub struct Named {
    pub name: String,
    pub text: String,
}

/// Whether the learner asks which declaration says something. "Explain this theorem" is another question.
fn asks_for_name(question: &str) -> bool {
    let low = question.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let thing = |w: &str| ["theorem", "lemma", "declaration", "definition"].contains(&w);
    // "Which theorem", "what Lean theorem", "is there a proved theorem", "find the theorem".
    let asks = |w: &str| ["which", "what", "there", "find", "name"].contains(&w);
    let near = words.iter().enumerate().any(|(i, w)| asks(w) && words[i + 1..].iter().take(3).any(|w| thing(w)));
    near && !low.starts_with("explain") && !low.contains("what does") && !low.contains("mean")
}

/// The declarations that fit a question for a name.
///
/// A question for a theorem gets theorems, and one for a definition gets definitions.
pub fn named(tools: &Tools, question: &str, scene: Option<&str>, most: usize) -> Vec<Named> {
    if wants(question) != Wants::Name || !asks_for_name(question) {
        return vec![];
    }
    let low = question.to_lowercase();
    let defined = low.contains("definition");
    let proved = !defined && ["theorem", "lemma", "prove", "states"].iter().any(|w| low.contains(w));
    let library = tools.knowledge().library();
    let fits = |name: &str| {
        library.find(name).is_none_or(|(_, _, d)| {
            let theorem = matches!(d.kind, gp_lean::DeclKind::Theorem | gp_lean::DeclKind::Lemma);
            !(proved && !theorem || defined && theorem)
        })
    };
    let found = tools.knowledge().search(&Query { text: question, scene, limit: 40, max_chars: 60_000 });
    found
        .into_iter()
        .filter(|p| p.kind == "declaration" && !p.text.starts_with("The proof is not complete") && fits(&p.title))
        .take(most)
        .map(|p| Named { text: clip(&p.text.split_whitespace().collect::<Vec<_>>().join(" "), 160), name: p.title })
        .collect()
}
