//! The tools of the assistant. A large model gets all of them as they are.
//! A small one gets five, with short descriptions and short results, and its slips are corrected.

use anyhow::{Result, anyhow, bail};
use gp_local::ToolSpec;
use gp_scene::{Params, SceneSpec};
use gp_sim::calc;
use serde_json::{Map, Value, json};
use std::fmt::Write;
use std::path::PathBuf;

/// What a tool established. The answer names these as its grounds.
#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    Computed { formula: String, value: f64 },
    Ran { scene: String, title: String, settings: String, held: bool },
    Checked(String),
    Saved(String),
}

pub struct Done {
    /// What the model reads.
    pub text: String,
    pub fact: Option<Fact>,
    /// The file and the line that the result comes from.
    pub place: Option<(PathBuf, u32)>,
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required})
}

fn calculator() -> ToolSpec {
    let names: Vec<_> = calc::CONSTANTS.iter().map(|(n, _)| *n).collect();
    ToolSpec {
        name: "calculate".into(),
        description: format!(
            "Exact arithmetic. Steps are separated by ';', as in \"L = 2; 2*pi*sqrt(L/g)\". SI constants: {}.",
            names.join(" ")
        ),
        parameters: object(json!({"formula": {"type": "string"}}), &["formula"]),
    }
}

pub fn specs(small: bool) -> Vec<ToolSpec> {
    let tool = |name: &str, description: &str, parameters| ToolSpec {
        name: name.into(),
        description: description.into(),
        parameters,
    };
    if small {
        return vec![
            calculator(),
            tool(
                "run_scene",
                "Runs a simulation and returns its readings.",
                object(
                    json!({"scene": {"type": "string"}, "params": {"type": "object", "description": "slider values by id"},
                           "t": {"type": "number"}}),
                    &["scene"],
                ),
            ),
            tool(
                "sweep",
                "Measures how one reading of a simulation depends on one slider.",
                object(
                    json!({"scene": {"type": "string"}, "slider": {"type": "string"}, "reading": {"type": "string"},
                           "from": {"type": "number"}, "to": {"type": "number"}}),
                    &["scene", "slider", "reading"],
                ),
            ),
            tool(
                "find_knowledge",
                "Searches the library of proved physics and the simulations.",
                object(json!({"question": {"type": "string"}}), &["question"]),
            ),
            tool(
                "read_declaration",
                "Shows the Lean source of one declaration.",
                object(json!({"name": {"type": "string"}}), &["name"]),
            ),
        ];
    }
    let mut all = vec![calculator()];
    all.extend(gp_mcp::tools().into_iter().map(|t| {
        tool(t["name"].as_str().unwrap_or(""), t["description"].as_str().unwrap_or(""), t["inputSchema"].clone())
    }));
    all.push(tool(
        "remember",
        "Keeps a note about the learner for later conversations, such as a goal or a gap. Only what the learner said or showed.",
        object(json!({"note": {"type": "string"}}), &["note"]),
    ));
    all
}

/// What the tool does, for the learner.
pub fn title(name: &str, args: &Value) -> String {
    let text = |k: &str| args[k].as_str().unwrap_or("").chars().take(80).collect::<String>();
    match name {
        "calculate" => format!("Calculate {}", text("formula")),
        "run_scene" => format!("Run the simulation {}", text("scene")),
        "sweep" => format!("Measure {} against {}", text("reading"), text("slider")),
        "find_knowledge" => format!("Search for {}", text("question")),
        "search_declarations" => format!("Search for {}", text("query")),
        "read_declaration" => format!("Read {}", text("name")),
        "related" => format!("Follow the links of {}", text("id")),
        "check_lean" => "Check a proof with the Lean kernel".into(),
        "check_scene" => "Check a simulation".into(),
        "save_scene" => "Save a simulation".into(),
        "list_scenes" => "List the simulations".into(),
        "judge_challenge" => "Get the answer from the simulator".into(),
        "remember" => "Remember a note".into(),
        other => other.replace('_', " "),
    }
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(str::to_owned).collect()
}

/// The scene that a name means, also when it is the title or nearly the id.
fn scene(name: &str) -> Result<SceneSpec> {
    let mut all = gp_sim::catalog();
    let clean = name.trim().trim_start_matches("scene:");
    if let Some(i) = all.iter().position(|s| s.id == clean || s.title.eq_ignore_ascii_case(clean)) {
        return Ok(all.swap_remove(i));
    }
    let want = words(clean);
    let score = |s: &SceneSpec| {
        let has = words(&format!("{} {}", s.id, s.title));
        want.iter().filter(|w| has.contains(w)).count()
    };
    all.sort_by_key(|s| std::cmp::Reverse(score(s)));
    let best = score(&all[0]);
    if best > 0 && best == want.len() && score(&all[1]) < best {
        return Ok(all.swap_remove(0));
    }
    let near: Vec<_> = all.iter().take(8).map(|s| s.id.as_str()).collect();
    bail!("no simulation is called {name:?}. Some that exist: {}", near.join(", "))
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Corrects what small models get almost right: numbers as text, labels in place of ids, titles in place of names.
fn mend(name: &str, args: Value) -> Result<Value> {
    let Value::Object(mut a) = args else { return Ok(json!({})) };
    for v in a.values_mut() {
        if let Value::String(s) = v
            && s.trim_start().starts_with('{')
            && let Ok(inner @ Value::Object(_)) = serde_json::from_str(s)
        {
            *v = inner;
        }
    }
    for k in ["t", "from", "to", "points", "limit"] {
        if let Some(n) = a.get(k).and_then(Value::as_str).and_then(|s| calc::calculate(s).ok()) {
            a.insert(k.into(), if matches!(k, "points" | "limit") { json!(n as u64) } else { json!(n) });
        }
    }
    if !matches!(name, "run_scene" | "sweep" | "judge_challenge") || a.contains_key("file") {
        return Ok(Value::Object(a));
    }
    let Some(wanted) = a.get("scene").and_then(Value::as_str) else { return Ok(Value::Object(a)) };
    let spec = scene(wanted)?;
    a.insert("scene".into(), spec.id.as_str().into());
    let id = |k: &str| {
        let p = spec.params.iter().find(|p| same(&p.id, k) || same(&p.label, k));
        p.map_or_else(|| k.to_owned(), |p| p.id.clone())
    };
    if let Some(Value::Object(given)) = a.get("params") {
        let mut params = Map::new();
        for (k, v) in given {
            let n = match v {
                Value::String(s) => calc::calculate(s).map_or_else(|_| v.clone(), |n| json!(n)),
                _ => v.clone(),
            };
            params.insert(id(k), n);
        }
        a.insert("params".into(), Value::Object(params));
    } else {
        a.remove("params");
    }
    if let Some(s) = a.get("slider").and_then(Value::as_str) {
        a.insert("slider".into(), id(s).into());
    }
    if let Some(r) = a.get("reading").and_then(Value::as_str)
        && let Some(label) = readings(&spec).into_iter().find(|l| same(l, r))
    {
        a.insert("reading".into(), label.into());
    }
    Ok(Value::Object(a))
}

fn readings(s: &SceneSpec) -> Vec<String> {
    let open = gp_sim::Source::Id(&s.id).open(&Params::new());
    open.map(|(_, scene)| scene.frame(0.0).readouts.into_iter().map(|r| r.label).collect()).unwrap_or_default()
}

/// What a model must know to run a scene, in one paragraph.
pub fn card(id: &str) -> Option<String> {
    let s = gp_sim::catalog().into_iter().find(|s| s.id == id)?;
    let sliders: Vec<_> = s
        .params
        .iter()
        .map(|p| {
            let unit = if p.unit.is_empty() { String::new() } else { format!(" {}", p.unit) };
            format!("{} ({}, {} to {}{unit}, now {})", p.id, p.label, p.min, p.max, p.default)
        })
        .collect();
    Some(format!(
        "Simulation \"{}\" ({}): {} Sliders: {}. Readings: {}.",
        s.id,
        s.title,
        s.idea,
        sliders.join("; "),
        readings(&s).join(", ")
    ))
}

fn number(v: &Value) -> String {
    v.as_f64().map_or_else(|| v.to_string(), calc::show)
}

pub fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_owned() } else { s.chars().take(max).collect::<String>() + "…" }
}

fn settings(v: &Value) -> String {
    let params = v["params"].as_object().into_iter().flatten().map(|(k, v)| format!("{k} = {}", number(v)));
    params
        .chain(v["t"].as_f64().filter(|t| *t > 0.0).map(|t| format!("t = {}", calc::show(t))))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A result in a few lines, because a small model reads slowly and loses its way in JSON.
fn brief(name: &str, v: &Value) -> String {
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let mut s = String::new();
    match name {
        "run_scene" => {
            let _ = writeln!(s, "With {}:", settings(v));
            for (i, r) in list("readings").iter().enumerate() {
                let unit = r["unit"].as_str().unwrap_or("");
                let _ = write!(s, "{} = {} {unit}", r["label"].as_str().unwrap_or(""), number(&r["value"]));
                let end = &v["end"]["readings"][i]["value"];
                if !end.is_null() && *end != r["value"] {
                    let _ = write!(s, " at the start, {} {unit} at the end", number(end));
                }
                s.push('\n');
            }
            for l in list("laws") {
                let holds = if l["holds"] == true { "holds" } else { "FAILED" };
                let _ = writeln!(s, "Law {}: {holds}", l["law"].as_str().unwrap_or(""));
            }
        }
        "sweep" => {
            let points = list("points");
            let step = points.len().div_ceil(7).max(1);
            let _ = writeln!(
                s,
                "{} -> {}",
                v["x"]["slider"].as_str().unwrap_or(""),
                v["y"]["reading"].as_str().unwrap_or("")
            );
            for p in points.iter().step_by(step) {
                let _ = writeln!(s, "{} -> {}", number(&p[0]), number(&p[1]));
            }
        }
        "find_knowledge" => {
            for p in list("passages").iter().take(6) {
                let _ = writeln!(
                    s,
                    "{}: {}",
                    p["title"].as_str().unwrap_or(""),
                    clip(p["text"].as_str().unwrap_or(""), 350)
                );
            }
            if s.is_empty() {
                s = "Nothing was found.".into();
            }
        }
        "read_declaration" => {
            let _ =
                write!(s, "{}\n{}", v["doc"].as_str().unwrap_or(""), clip(v["source"].as_str().unwrap_or(""), 1200));
        }
        _ => s = v.to_string(),
    }
    s.trim().to_owned()
}

pub fn call(tools: &gp_mcp::Tools, name: &str, args: &Value, small: bool) -> Result<Done> {
    if name == "calculate" {
        let formula = args["formula"].as_str().or_else(|| args["expression"].as_str()).unwrap_or("");
        let value = calc::calculate(formula).map_err(|e| anyhow!(e))?;
        let fact = Fact::Computed { formula: formula.trim().into(), value };
        return Ok(Done { text: calc::show(value), fact: Some(fact), place: None });
    }
    let args = mend(name, args.clone())?;
    let known = || specs(small).into_iter().map(|t| t.name).collect::<Vec<_>>().join(", ");
    let v = tools
        .call(name, args.clone())
        .ok_or_else(|| anyhow!("no tool is called {name:?}. Use one of: {}", known()))??;
    let title = |id: &str| gp_sim::catalog().into_iter().find(|s| s.id == id).map_or_else(|| id.into(), |s| s.title);
    let id = v["scene"].as_str().unwrap_or("").to_owned();
    let fact = match name {
        "run_scene" => Some(Fact::Ran {
            title: title(&id),
            held: v["laws"].as_array().is_none_or(|l| l.iter().all(|l| l["holds"] == true)),
            settings: settings(&v),
            scene: id,
        }),
        "sweep" => Some(Fact::Ran {
            title: title(&id),
            held: v["worst_law"].as_f64().unwrap_or(0.0) <= 1.0,
            settings: format!("{} swept", v["x"]["slider"].as_str().unwrap_or("")),
            scene: id,
        }),
        "check_lean" => {
            let all = v["theorems"].as_array().into_iter().flatten().filter_map(Value::as_str);
            Some(Fact::Checked(all.collect::<Vec<_>>().join(", ")))
        }
        "save_scene" => v["path"].as_str().map(|p| Fact::Saved(p.into())),
        _ => None,
    };
    let text = if small { brief(name, &v) } else { clip(&v.to_string(), 40_000) };
    let place = (name == "read_declaration")
        .then(|| tools.knowledge().library().find(v["name"].as_str()?).map(|(dir, e, d)| (dir.join(&e.path), d.line)))
        .flatten();
    Ok(Done { text, fact, place })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> gp_mcp::Tools {
        gp_mcp::Tools::new(std::env::temp_dir())
    }

    #[test]
    fn a_small_model_may_slip_and_still_gets_its_numbers() {
        let t = tools();
        // The title for the id, the label for the slider, and a number as text.
        let spec = scene("simple-pendulum").unwrap();
        let p = &spec.params[0];
        let args = json!({"scene": spec.title, "params": {p.label.to_uppercase(): p.max.to_string()}});
        let done = call(&t, "run_scene", &args, true).unwrap();
        assert!(done.text.contains(&format!("{} = {}", p.id, calc::show(p.max))), "{}", done.text);
        assert!(matches!(done.fact, Some(Fact::Ran { held: true, .. })));
        let e = call(&t, "run_scene", &json!({"scene": "banana"}), true).err().unwrap().to_string();
        assert!(e.contains("Some that exist"), "{e}");
        let e = call(&t, "fly", &json!({}), true).err().unwrap().to_string();
        assert!(e.contains("calculate, run_scene"), "{e}");
    }

    #[test]
    fn a_reading_that_changes_shows_its_end_too() {
        let done = call(&tools(), "run_scene", &json!({"scene": "blackbody"}), true).unwrap();
        assert!(done.text.contains("Temperature = 1000 K at the start, 5800 K at the end"), "{}", done.text);
    }

    #[test]
    fn the_calculator_answers_in_short() {
        let done = call(&tools(), "calculate", &json!({"formula": "L = 2; 2*pi*sqrt(L/9.81)"}), true).unwrap();
        assert_eq!(done.text, "2.83701");
    }

    #[test]
    fn every_scene_has_a_card() {
        for s in gp_sim::catalog() {
            assert!(card(&s.id).unwrap().contains("Readings: "), "{}", s.id);
        }
    }

    #[test]
    fn a_large_model_gets_every_tool() {
        let names: Vec<_> = specs(false).into_iter().map(|t| t.name).collect();
        assert_eq!(names.len(), gp_mcp::tools().len() + 2);
        assert!(specs(true).iter().all(|t| names.contains(&t.name)));
    }
}
