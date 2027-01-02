//! The tools as a model sees them, and the repair of calls that are almost right.
//!
//! A large model gets every tool of `gp mcp`. A small one gets four, with short
//! descriptions and results in a few plain lines, because each token of a
//! prompt costs it time and attention.

use crate::Ground;
use crate::quantities::{Wants, measured, wants, worked};
use gp_know::Query;
use gp_local::{ToolCall, ToolSpec};
use gp_mcp::Tools;
use gp_scene::{ParamSpec, SceneSpec};
use serde_json::{Map, Value, json};
use std::fmt::Write;

/// The result of a call, for the model and for the gate.
pub struct Outcome {
    pub ok: bool,
    pub text: String,
}

pub fn all() -> Vec<ToolSpec> {
    gp_mcp::list()
        .into_iter()
        .map(|t| ToolSpec {
            name: t["name"].as_str().unwrap_or("").to_owned(),
            description: t["description"].as_str().unwrap_or("").to_owned(),
            parameters: t["inputSchema"].clone(),
        })
        .collect()
}

pub fn few() -> Vec<ToolSpec> {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| ToolSpec {
        name: name.into(),
        description: description.into(),
        parameters: json!({"type": "object", "properties": properties, "required": required}),
    };
    vec![
        tool(
            "calculate",
            "Works out a formula. Put the numbers of the question into it, in SI units.",
            json!({"formula": {"type": "string", "description": "+ - * / ^ ( ) sqrt sin cos tan asin acos atan exp ln pi. Angles are in radians. Known: c g G h hbar kB qe me mp NA R eps0 ke sigma Msun Mearth Rearth AU"}}),
            &["formula"],
        ),
        tool(
            "run_scene",
            "Runs a simulation and returns its readings.",
            json!({"scene": {"type": "string", "description": "Id of the simulation"},
                   "params": {"type": "object", "description": "Slider values by id, such as {\"m\": 2, \"k\": 8}"},
                   "t": {"type": "number", "description": "Seconds, default 0"}}),
            &["scene"],
        ),
        tool(
            "find_knowledge",
            "Searches the simulations and the library of proved theorems.",
            json!({"question": {"type": "string"}}),
            &["question"],
        ),
    ]
}

/// A number as short as its meaning allows.
pub fn short(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let size = v.abs().log10().floor();
    if !(-4.0..7.0).contains(&size) {
        return format!("{v:.4e}");
    }
    let places = (4.0 - size).clamp(0.0, 8.0) as usize;
    let s = format!("{v:.places$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
}

fn slider(p: &ParamSpec) -> String {
    if !p.options.is_empty() {
        let all: Vec<_> = p.options.iter().enumerate().map(|(i, o)| format!("{i} = {o}")).collect();
        return format!("{} ({}: {})", p.id, p.label.to_lowercase(), all.join(", "));
    }
    let unit = if p.unit.is_empty() { String::new() } else { format!(" {}", p.unit) };
    format!("{} ({}, {} to {}{unit})", p.id, p.label.to_lowercase(), short(p.min), short(p.max))
}

fn readings(id: &str) -> Vec<String> {
    let found = gp_sim::open(id, &Default::default());
    found.map_or(vec![], |(_, s)| s.frame(0.0).readouts.into_iter().map(|r| r.label).collect())
}

/// What a model has to know to run a scene.
pub fn card(s: &SceneSpec) -> String {
    let sliders: Vec<_> = s.params.iter().map(slider).collect();
    format!(
        "Simulation \"{}\": {} Sliders: {}. Readings: {}.",
        s.id,
        s.idea.trim(),
        sliders.join("; "),
        readings(&s.id).join(", ")
    )
}

fn squash(s: &str, most: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    match s.char_indices().nth(most) {
        Some((i, _)) => format!("{}…", s[..i].trim_end()),
        None => s,
    }
}

/// Something to read before the question.
pub struct Note {
    pub text: String,
    /// What was measured or worked out for it.
    pub ground: Option<Ground>,
}

/// The declarations of the library that fit a question: the name, and what it says.
///
/// A question for a theorem gets theorems, and one for a definition gets definitions.
pub fn named(tools: &Tools, question: &str, scene: Option<&str>, most: usize) -> Vec<(String, String)> {
    let low = question.to_lowercase();
    let proved = ["theorem", "lemma", "prove", "states"].iter().any(|w| low.contains(w));
    let defined = !proved && low.contains("defin");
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
        // An open proof teaches a small model nothing.
        .filter(|p| p.kind == "declaration" && !p.text.starts_with("The proof is not complete") && fits(&p.title))
        .take(most)
        .map(|p| (p.title, squash(&p.text, 160)))
        .collect()
}

/// What fits a question: formulas and simulations, run with its numbers where they fit, and theorems.
///
/// Every line that does not help makes a small model worse, so the kind of question decides what is shown.
pub fn evidence(tools: &Tools, question: &str, scene: Option<&str>) -> Vec<Note> {
    let found = tools.knowledge().search(&Query { text: question, scene, limit: 20, max_chars: 20_000 });
    let catalog = gp_sim::catalog();
    let mut ids: Vec<&str> = scene.into_iter().collect();
    for id in found.iter().filter_map(|p| p.id.strip_prefix("scene:")) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let scenes: Vec<&SceneSpec> = ids.into_iter().filter_map(|id| catalog.iter().find(|s| s.id == id)).collect();
    let ground = |tool: &str, what: String| Some(Ground { tool: tool.into(), what });
    let theorems = |most: usize| {
        let all = named(tools, question, scene, most);
        all.into_iter()
            .map(|(n, t)| Note { text: format!("The name {n} stands for: {t}"), ground: None })
            .collect::<Vec<_>>()
    };
    let wants = wants(question);
    if wants == Wants::Name {
        return theorems(6);
    }
    let formulas = worked(question, if wants == Wants::Words { 1 } else { 3 });
    let best = formulas.first().and_then(|n| Some((n.value?, n.used)));
    let mut out: Vec<Note> = formulas
        .into_iter()
        .map(|n| Note { ground: n.worked.and_then(|w| ground("calculate", w)), text: n.text })
        .collect();
    if wants == Wants::Words {
        out.extend(scenes.iter().take(2).map(|s| Note {
            text: format!("{}: {} {}", s.title, s.idea.trim(), squash(&s.explore.join(" "), 300)),
            ground: None,
        }));
        out.extend(theorems(3));
        return out;
    }
    if wants == Wants::Number {
        for s in scenes.iter().take(3) {
            if let Some(m) = measured(question, s) {
                let set: Vec<_> = m.params.iter().map(|(k, v)| format!("{k} = {}", short(*v))).collect();
                let note = |text: &str| Note {
                    text: format!("Simulation \"{}\". {text}", s.id),
                    ground: ground("run_scene", format!("{} with {}", s.id, set.join(", "))),
                };
                if m.exact {
                    return vec![note(&m.text)];
                }
                if let Some(((value, kind), used)) = best {
                    // A formula and a simulation that say the same leave nothing to choose.
                    if let Some(text) = m.agrees(value, kind) {
                        out.truncate(1);
                        out.push(note(&text));
                        return out;
                    }
                    // A simulation that leaves out a number of the question answers another one.
                    if m.used < used {
                        continue;
                    }
                }
                out.push(note(&m.text));
            }
        }
    }
    if out.iter().any(|n| n.ground.is_some()) {
        out.retain(|n| n.ground.is_some());
    } else {
        // Nothing could be worked out, so the model needs to know what it can run.
        out.extend(scenes.iter().take(2).map(|s| Note { text: card(s), ground: None }));
    }
    out
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| {
        let s = v.as_str()?.trim();
        let end =
            s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(s.len());
        s[..end].parse().ok()
    })
}

fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// The slider that a model means: by id, symbol or label.
fn meant<'a>(spec: &'a SceneSpec, key: &str) -> Option<&'a ParamSpec> {
    let k = plain(key);
    let all = || spec.params.iter();
    all()
        .find(|p| p.id == key)
        .or_else(|| all().find(|p| plain(&p.id) == k || plain(&p.symbol) == k || plain(&p.label) == k))
        .or_else(|| {
            let mut near =
                all().filter(|p| k.len() > 2 && (plain(&p.label).contains(&k) || k.contains(&plain(&p.label))));
            near.next().filter(|_| near.next().is_none())
        })
}

/// Brings the arguments of `run_scene` into the form of the tool: sliders by id, numbers as numbers, choices by index.
fn repair_run(args: &Value) -> Value {
    let Some(o) = args.as_object() else { return args.clone() };
    let given = o.get("scene").or_else(|| o.get("id")).or_else(|| o.get("name")).and_then(Value::as_str).unwrap_or("");
    let wanted = plain(given.trim_start_matches("scene:"));
    let catalog = gp_sim::catalog();
    let exact = catalog.iter().find(|s| plain(&s.id) == wanted || plain(&s.title) == wanted);
    // "Simulation orbit-transfer" names orbit-transfer, and not orbit.
    let inside = || catalog.iter().filter(|s| wanted.contains(&plain(&s.id))).max_by_key(|s| s.id.len());
    let Some(spec) = exact.or_else(inside) else { return args.clone() };
    let mut params = Map::new();
    let mut t = o.get("t").and_then(number);
    let outside = o.iter().filter(|(k, _)| !matches!(k.as_str(), "scene" | "id" | "name" | "t" | "params"));
    for (k, v) in o.get("params").and_then(Value::as_object).into_iter().flatten().chain(outside) {
        match meant(spec, k) {
            Some(p) => {
                let choice = v.as_str().and_then(|s| p.options.iter().position(|o| plain(o).contains(&plain(s))));
                let v = choice.map(|i| json!(i)).or_else(|| number(v).map(|n| json!(n))).unwrap_or(v.clone());
                params.insert(p.id.clone(), v);
            }
            None if matches!(k.as_str(), "t" | "time") && number(v).is_some() => t = t.or(number(v)),
            // The tool refuses it and lists the right names.
            None => {
                params.insert(k.clone(), v.clone());
            }
        }
    }
    let mut out = json!({"scene": spec.id, "params": params});
    if let Some(t) = t {
        out["t"] = json!(t.clamp(0.0, spec.duration));
    }
    out
}

/// A formula as people write it, in the signs that the calculator knows.
pub fn repair_formula(s: &str) -> String {
    let mut s = s.trim().trim_matches(['`', '$']).to_owned();
    for (from, to) in [
        ("**", "^"),
        ("×", "*"),
        ("·", "*"),
        ("÷", "/"),
        ("−", "-"),
        ("π", "pi"),
        ("√", "sqrt"),
        ("ħ", "hbar"),
        ("²", "^2"),
        ("³", "^3"),
        ("math.", ""),
        ("np.", ""),
        ("log10(", "(1/ln(10))*ln("),
        ("log2(", "(1/ln(2))*ln("),
        ("log(", "ln("),
        ("arcsin", "asin"),
        ("arccos", "acos"),
        ("arctan", "atan"),
        ("degrees(", "(180/pi)*("),
        ("radians(", "(pi/180)*("),
    ] {
        s = s.replace(from, to);
    }
    s
}

/// Runs a call. `small` shortens what comes back.
pub fn run(tools: &Tools, call: &ToolCall, small: bool) -> Outcome {
    let mut args = call.args.clone();
    match call.name.as_str() {
        "run_scene" => args = repair_run(&args),
        "calculate" => {
            if let Some(f) = args["formula"].as_str().or_else(|| args["expression"].as_str()) {
                args = json!({"formula": repair_formula(f)});
            }
        }
        _ => {}
    }
    if small && call.name == "find_knowledge" {
        let question = args["question"].as_str().unwrap_or("");
        let found = evidence(tools, question, None);
        let text = found.into_iter().map(|n| format!("- {}\n", n.text)).collect::<String>();
        return Outcome { ok: true, text: if text.is_empty() { "Nothing found.".into() } else { text } };
    }
    match tools.call(&call.name, args.clone()) {
        None => Outcome { ok: false, text: format!("There is no tool {:?}.", call.name) },
        Some(Err(e)) => Outcome { ok: false, text: format!("Error: {e:#}.") },
        Some(Ok(v)) if small => Outcome { ok: true, text: brief(&call.name, &args, &v) },
        Some(Ok(v)) => Outcome { ok: true, text: v.to_string() },
    }
}

fn brief(name: &str, args: &Value, v: &Value) -> String {
    match name {
        "calculate" => {
            let mut s = String::new();
            for (n, x) in v["steps"].as_object().into_iter().flatten() {
                let _ = writeln!(s, "{n} = {}", short(x.as_f64().unwrap_or(f64::NAN)));
            }
            s + &format!("Result: {}", short(v["value"].as_f64().unwrap_or(f64::NAN)))
        }
        "run_scene" => {
            let mut s = String::new();
            for r in v["readings"].as_array().into_iter().flatten() {
                let value = r["value"].as_f64().unwrap_or(f64::NAN);
                let _ = writeln!(
                    s,
                    "{} = {} {}",
                    r["label"].as_str().unwrap_or(""),
                    short(value),
                    r["unit"].as_str().unwrap_or("")
                );
            }
            let given = args["params"].as_object();
            let kept: Vec<_> = v["params"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| given.is_none_or(|g| !g.contains_key(*k)))
                .map(|(k, x)| format!("{k} = {}", short(x.as_f64().unwrap_or(f64::NAN))))
                .collect();
            if !kept.is_empty() {
                let _ = writeln!(s, "You did not set: {}.", kept.join(", "));
            }
            let laws = v["laws"].as_array().map_or(&[][..], Vec::as_slice);
            s += match laws.iter().all(|l| l["holds"] == true) {
                true => "Every law held.",
                false => "A law did not hold, so do not trust these readings.",
            };
            s
        }
        _ => v.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_that_are_almost_right_are_repaired() {
        for args in [
            json!({"scene": "orbit", "params": {"a": 1.5}}),
            json!({"scene": "orbit", "a": "1.5 AU"}),
            json!({"scene": "Orbits and vis-viva", "params": {"a": "1.5"}}),
            json!({"scene": "scene:orbit", "params": {"Semi-major axis": 1.5}}),
        ] {
            assert_eq!(repair_run(&args)["params"], json!({"a": 1.5}), "{args}");
        }
        let run =
            repair_run(&json!({"scene": "harmonic-oscillator", "params": {"method": "Explicit Euler"}, "t": "99"}));
        assert_eq!(run, json!({"scene": "harmonic-oscillator", "params": {"method": 2}, "t": 12.0}));
        // What nobody can guess stays wrong, so that the tool can say so.
        assert_eq!(repair_run(&json!({"scene": "orbit", "params": {"colour": 1}}))["params"], json!({"colour": 1}));
    }

    #[test]
    fn formulas_are_read_as_people_write_them() {
        let value = |s: &str| gp_sim::dsl::calculate(&repair_formula(s)).unwrap().last().unwrap().1;
        assert!((value("√(2 × 20 / 9.8)") - 2.0203).abs() < 1e-3);
        assert!((value("2·π·math.sqrt(1)") - 6.2832).abs() < 1e-3);
        assert!((value("log10(1000) + 3**2") - 12.0).abs() < 1e-9);
    }

    #[test]
    fn numbers_are_short() {
        for (v, s) in [
            (2.0203050, "2.0203"),
            (1200.0, "1200"),
            (9.11e-31, "9.1100e-31"),
            (0.1111111, "0.11111"),
            (-1.51, "-1.51"),
        ] {
            assert_eq!(short(v), s);
        }
    }
}
