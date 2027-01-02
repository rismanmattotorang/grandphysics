use anyhow::{Context, Result, anyhow, bail, ensure};
use gp_ai::LeanGate;
use gp_know::{Knowledge, Library, Query};
use gp_lean::Decl;
use gp_scene::{Params, SceneSpec};
use gp_sim::Source;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// More points than this tell a model nothing new and fill its context.
const MAX_POINTS: usize = 101;

/// What an agent can do in one project folder.
pub struct Tools {
    root: PathBuf,
    library: OnceLock<Arc<Library>>,
    knowledge: OnceLock<Knowledge>,
    gate: LeanGate,
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

pub fn list() -> Vec<Value> {
    let scene = json!({"type": "string", "description": "Id of a built-in scene, from list_scenes"});
    let file = json!({"type": "string", "description": "The text of a .gpscene.json file, instead of `scene`"});
    let params = json!({"type": "object", "additionalProperties": {"type": "number"}, "description": "Slider values by id. Missing ones take their default."});
    let tool = |name: &str, title: &str, description: &str, input: Value, writes: bool| {
        json!({"name": name, "title": title, "description": description, "inputSchema": input,
               "annotations": {"title": title, "readOnlyHint": !writes, "destructiveHint": false, "openWorldHint": false}})
    };
    vec![
        tool(
            "list_scenes",
            "List the simulations",
            "Every built-in simulation with its idea, its sliders and the Lean declarations behind it.",
            schema(json!({}), &[]),
            false,
        ),
        tool(
            "run_scene",
            "Run a simulation",
            "Runs a scene and returns its readings at time t, and every law with the measured error and its tolerance.",
            schema(
                json!({"scene": scene, "file": file, "params": params, "t": {"type": "number", "description": "Seconds, default 0"}}),
                &[],
            ),
            false,
        ),
        tool(
            "sweep",
            "Measure one reading against one slider",
            "Runs a scene at evenly spaced settings of one slider. Returns the points, and the largest law error as a fraction of its tolerance (worst_law, at most 1 when every law held).",
            schema(
                json!({"scene": scene, "file": file, "params": params,
                       "slider": {"type": "string", "description": "Id of the slider to move"},
                       "reading": {"type": "string", "description": "Label of the reading to record"},
                       "from": {"type": "number"}, "to": {"type": "number"},
                       "points": {"type": "integer", "minimum": 2, "maximum": MAX_POINTS, "description": "Default 21"},
                       "t": {"type": "number", "description": "Time of the reading, default 0"}}),
                &["slider", "reading"],
            ),
            false,
        ),
        tool(
            "calculate",
            "Work out a formula",
            "Evaluates arithmetic exactly as written. Use it for every number that no simulation measures. Convert to SI units first.",
            schema(
                json!({"formula": {"type": "string", "description": format!(
                    "Numbers, + - * / ^ and {}. Steps are allowed: v = 72/3.6; v^2/(2*5). Known constants in SI units: {}.",
                    gp_sim::dsl::FUNCTIONS,
                    gp_sim::dsl::CONSTANTS.iter().map(|c| format!("{} ({})", c.0, c.2)).collect::<Vec<_>>().join(", "),
                )}}),
                &["formula"],
            ),
            false,
        ),
        tool(
            "judge_challenge",
            "Get the answer to a scene's question",
            "Runs both settings of the scene's question and returns the right option. Call it only after the learner has answered.",
            schema(json!({"scene": scene, "file": file}), &[]),
            false,
        ),
        tool(
            "find_knowledge",
            "Find what answers a question",
            "Takes a question in plain words. Returns theorems, explanations, scenes and concepts, best first, each with an id, its source and why it was found. Start here, and cite the ids that you use. When no passage is about the question, ask again in the terms of the field.",
            schema(
                json!({"question": {"type": "string"},
                       "scene": {"type": "string", "description": "Id of the scene that the learner has open, if any"},
                       "limit": {"type": "integer", "minimum": 1, "maximum": 20, "description": "Default 6"},
                       "max_chars": {"type": "integer", "minimum": 200, "maximum": 20000, "description": "Most characters to return, default 4000"}}),
                &["question"],
            ),
            false,
        ),
        tool(
            "related",
            "Follow the links of a result",
            "What a declaration uses and what uses it, the scenes that show it, its section and its concepts, each with the file and line that shows the link.",
            schema(
                json!({"id": {"type": "string", "description": "An id from find_knowledge, or the full name of a declaration"},
                       "limit": {"type": "integer", "minimum": 1, "maximum": 50, "description": "Default 15"}}),
                &["id"],
            ),
            false,
        ),
        tool(
            "search_declarations",
            "Search the Lean library by name",
            "Finds definitions and theorems whose name or docstring contains every word of the query. Use it when you know part of a name.",
            schema(
                json!({"query": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": 50, "description": "Default 15"}}),
                &["query"],
            ),
            false,
        ),
        tool(
            "read_declaration",
            "Read a Lean declaration",
            "The full source of one declaration, its docstring, its file, and whether its proof is complete.",
            schema(json!({"name": {"type": "string", "description": "Fully qualified name"}}), &["name"]),
            false,
        ),
        tool(
            "scene_format",
            "Learn the scene format",
            "The rules for .gpscene.json files with a complete example. Read it before writing one.",
            schema(json!({}), &[]),
            false,
        ),
        tool(
            "check_scene",
            "Check a scene file",
            "Parses and runs a scene at its defaults and at both ends of every slider. It is refused when a law drifts, a cited Lean name does not exist, or its question does not have exactly one right answer.",
            schema(json!({"file": {"type": "string", "description": "The text of the .gpscene.json file"}}), &["file"]),
            false,
        ),
        tool(
            "save_scene",
            "Save a scene that passes",
            "Runs check_scene, then writes scenes/<id>.gpscene.json in the project. Never replaces a file.",
            schema(json!({"file": {"type": "string", "description": "The text of the .gpscene.json file"}}), &["file"]),
            true,
        ),
        tool(
            "check_lean",
            "Check a proof with the Lean kernel",
            "Runs Lean on a file. It is refused when it uses sorry, new axioms or metaprogramming, and accepted only when the kernel accepts every theorem.",
            schema(
                json!({"source": {"type": "string", "description": "A complete Lean 4 file"},
                       "imports": {"type": "array", "items": {"type": "string"}, "description": "Modules the file may import"}}),
                &["source"],
            ),
            false,
        ),
    ]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    scene: Option<String>,
    file: Option<String>,
}

impl Which {
    fn source(&self) -> Result<Source<'_>> {
        match (&self.scene, &self.file) {
            (Some(id), None) => Ok(Source::Id(id)),
            (None, Some(text)) => Ok(Source::File(text)),
            _ => bail!("give either `scene` or `file`"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    scene: Option<String>,
    file: Option<String>,
    #[serde(default)]
    params: Params,
    #[serde(default)]
    t: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sweep {
    scene: Option<String>,
    file: Option<String>,
    #[serde(default)]
    params: Params,
    slider: String,
    reading: String,
    from: Option<f64>,
    to: Option<f64>,
    points: Option<usize>,
    #[serde(default)]
    t: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    query: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Find {
    question: String,
    scene: Option<String>,
    limit: Option<usize>,
    max_chars: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Related {
    id: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Formula {
    formula: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    file: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lean {
    source: String,
    #[serde(default)]
    imports: Vec<String>,
}

fn parse<T: DeserializeOwned>(v: Value) -> Result<T> {
    serde_json::from_value(v).context("these arguments do not fit the tool")
}

/// A wrong name is an error, because a silent default would answer another question.
fn known(spec: &SceneSpec, params: &Params) -> Result<()> {
    for (id, v) in params {
        let Some(p) = spec.params.iter().find(|p| &p.id == id) else {
            let all: Vec<_> = spec.params.iter().map(|p| p.id.as_str()).collect();
            bail!("no slider {id:?}. This scene has: {}", all.join(", "));
        };
        ensure!((p.min..=p.max).contains(v), "{id} = {v} is outside its range, {} to {}", p.min, p.max);
    }
    Ok(())
}

impl Tools {
    pub fn new(root: PathBuf) -> Self {
        let lake = ["lakefile.toml", "lakefile.lean"].iter().any(|f| root.join(f).exists());
        // An app started from the desktop often has no elan on its path.
        let elan = |name: &str| {
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
            let path = home.map(|h| PathBuf::from(h).join(".elan/bin").join(name));
            path.filter(|p| p.exists()).map_or_else(|| name.to_owned(), |p| p.to_string_lossy().into_owned())
        };
        let lean = std::env::var("GP_LEAN").unwrap_or_else(|_| elan("lean"));
        let command = if lake { vec![elan("lake"), "env".into(), lean] } else { vec![lean] };
        let gate = LeanGate {
            command,
            dir: lake.then(|| root.clone()),
            allowed_imports: vec![],
            timeout: Duration::from_secs(300),
        };
        Self { root, library: OnceLock::new(), knowledge: OnceLock::new(), gate }
    }

    fn library(&self) -> &Arc<Library> {
        self.library.get_or_init(|| Arc::new(Library::load(std::slice::from_ref(&self.root))))
    }

    /// The graph over the same library. Reading it takes one to two seconds, so only the first question pays.
    pub fn knowledge(&self) -> &Knowledge {
        self.knowledge.get_or_init(|| Knowledge::new(self.library().clone()))
    }

    /// `None` when there is no such tool.
    pub fn call(&self, name: &str, args: Value) -> Option<Result<Value>> {
        Some(match name {
            "list_scenes" => parse::<Nothing>(args).map(|_| list_scenes()),
            "run_scene" => parse(args).and_then(run_scene),
            "sweep" => parse(args).and_then(sweep),
            "calculate" => parse(args).and_then(|a| calculate(&a)),
            "judge_challenge" => parse(args).and_then(judge),
            "find_knowledge" => parse(args).and_then(|a| self.find(&a)),
            "related" => parse(args).and_then(|a| self.related(&a)),
            "search_declarations" => parse(args).map(|a| self.search(&a)),
            "read_declaration" => parse::<Name>(args).and_then(|a| self.read(&a.name)),
            "scene_format" => parse::<Nothing>(args).map(|_| json!({"format": gp_ai::scene_system()})),
            "check_scene" => parse::<File>(args).and_then(|a| self.check_scene(&a.file)).map(|(_, v)| v),
            "save_scene" => parse::<File>(args).and_then(|a| self.save_scene(&a.file)),
            "check_lean" => parse(args).and_then(|a| self.check_lean(a)),
            _ => return None,
        })
    }

    fn find(&self, a: &Find) -> Result<Value> {
        let k = self.knowledge();
        if let Some(scene) = &a.scene {
            ensure!(k.graph().get(&format!("scene:{scene}")).is_some(), "no scene {scene:?}; see list_scenes");
        }
        let q = Query {
            text: &a.question,
            scene: a.scene.as_deref(),
            limit: a.limit.unwrap_or(6).clamp(1, 20),
            max_chars: a.max_chars.unwrap_or(4000).clamp(200, 20_000),
        };
        let mut out = json!({"passages": k.search(&q)});
        if k.library().is_empty() {
            out["note"] = "No Lean library is here, so only scenes answer. Clone PhysLib with `gp repo update`.".into();
        }
        Ok(out)
    }

    fn related(&self, a: &Related) -> Result<Value> {
        let (k, limit) = (self.knowledge(), a.limit.unwrap_or(15).clamp(1, 50));
        let links = k.related(&a.id, limit).or_else(|| k.related(&format!("decl:{}", a.id), limit));
        let links = links.with_context(|| format!("nothing has the id {:?}; ids come from find_knowledge", a.id))?;
        Ok(json!({"id": a.id, "links": links}))
    }

    fn search(&self, a: &Search) -> Value {
        let limit = a.limit.unwrap_or(15).clamp(1, 50);
        let hits: Vec<_> = self
            .library()
            .repos()
            .flat_map(|(_, ix)| ix.search(&a.query, limit))
            .take(limit)
            .map(|(module, d)| json!({"name": d.name, "kind": d.kind, "module": module, "signature": squash(&d.signature), "doc": d.doc}))
            .collect();
        let mut out = json!({"declarations": hits});
        if self.library().is_empty() {
            out["note"] = "No Lean library is here. Clone PhysLib with `gp repo update`.".into();
        }
        out
    }

    fn read(&self, name: &str) -> Result<Value> {
        let (dir, entry, d) = self.library().find(name).with_context(|| format!("no declaration named {name:?}"))?;
        let text = std::fs::read_to_string(dir.join(&entry.path))?;
        let source = excerpt(&text, d, &entry.decls);
        Ok(json!({"name": d.name, "kind": d.kind, "doc": d.doc, "source": source, "path": entry.path, "line": d.line,
                 "proof_is_complete": !d.sorry}))
    }

    fn check_scene(&self, text: &str) -> Result<(SceneSpec, Value)> {
        let spec = gp_ai::check_scene(text)?;
        for l in &spec.lean {
            let (_, _, d) =
                self.library().find(&l.name).with_context(|| format!("the Lean name {:?} does not exist", l.name))?;
            ensure!(!d.sorry, "the proof of {:?} is not complete", l.name);
        }
        let mut runs = 1;
        for p in &spec.params {
            for v in [p.min, p.max] {
                let (_, scene) = Source::File(text).open(&[(p.id.clone(), v)].into()).map_err(|e| anyhow!(e))?;
                if let Some(c) = scene.checks().into_iter().find(|c| !c.holds()) {
                    bail!("with {} = {v}, {:?} has error {:.3e} > {:.3e}", p.id, c.law, c.residual, c.tolerance);
                }
                runs += 1;
            }
        }
        let note = if spec.challenge.is_none() { "It has no question yet." } else { "" };
        let v = json!({"accepted": true, "id": spec.id, "runs": runs, "cites": spec.lean.len(), "note": note});
        Ok((spec, v))
    }

    fn save_scene(&self, text: &str) -> Result<Value> {
        let (spec, mut report) = self.check_scene(text)?;
        let dir = self.root.join("scenes");
        std::fs::create_dir_all(&dir)?;
        // `validate` limits an id to letters, digits, '-' and '_', so the name cannot leave the folder.
        let path = dir.join(format!("{}.gpscene.json", spec.id));
        let mut file = std::fs::File::create_new(&path).with_context(|| format!("{} exists", path.display()))?;
        std::io::Write::write_all(&mut file, text.as_bytes())?;
        report["path"] = path.strip_prefix(&self.root).unwrap_or(&path).to_string_lossy().into();
        Ok(report)
    }

    fn check_lean(&self, a: Lean) -> Result<Value> {
        for m in &a.imports {
            let first = m.split('.').next().unwrap_or("");
            // These let a file run programs while it is checked.
            ensure!(!matches!(first, "Lean" | "Lake" | "Init" | "Std" | ""), "{m:?} may not be imported");
        }
        let gate = LeanGate {
            allowed_imports: a.imports,
            command: self.gate.command.clone(),
            dir: self.gate.dir.clone(),
            ..self.gate
        };
        Ok(json!({"accepted": true, "theorems": gate.check(&a.source)?}))
    }
}

fn list_scenes() -> Value {
    let one = |s: SceneSpec| {
        let (_, scene) = Source::Id(&s.id).open(&Params::new()).ok()?;
        let readings: Vec<_> = scene.frame(0.0).readouts.into_iter().map(|r| r.label).collect();
        let sliders: Vec<_> = s
            .params
            .iter()
            .map(|p| {
                json!({"id": p.id, "label": p.label, "unit": p.unit, "min": p.min, "max": p.max, "default": p.default, "options": p.options})
            })
            .collect();
        let lean: Vec<_> = s.lean.iter().map(|l| &l.name).collect();
        Some(
            json!({"id": s.id, "title": s.title, "idea": s.idea, "duration": s.duration, "sliders": sliders, "readings": readings,
                    "lean": lean, "question": s.challenge.map(|c| json!({"ask": c.ask, "options": c.options.iter().map(|o| &o.text).collect::<Vec<_>>()}))}),
        )
    };
    json!({"scenes": gp_sim::catalog().into_iter().filter_map(one).collect::<Vec<_>>()})
}

fn run_scene(a: Run) -> Result<Value> {
    let which = Which { scene: a.scene, file: a.file };
    let (spec, scene) = which.source()?.open(&a.params).map_err(|e| anyhow!(e))?;
    known(&spec, &a.params)?;
    ensure!((0.0..=spec.duration).contains(&a.t), "t must be between 0 and {}", spec.duration);
    let laws: Vec<_> = scene
        .checks()
        .into_iter()
        .map(|c| json!({"law": c.law, "holds": c.holds(), "error": c.residual, "tolerance": c.tolerance, "proved_as": c.lean}))
        .collect();
    Ok(
        json!({"scene": spec.id, "t": a.t, "params": spec.sanitize(&a.params), "readings": scene.frame(a.t).readouts, "laws": laws}),
    )
}

fn sweep(a: Sweep) -> Result<Value> {
    let which = Which { scene: a.scene, file: a.file };
    let source = which.source()?;
    let (spec, _) = source.open(&a.params).map_err(|e| anyhow!(e))?;
    known(&spec, &a.params)?;
    let Some(p) = spec.params.iter().find(|p| p.id == a.slider) else {
        return known(&spec, &[(a.slider, 0.0)].into()).map(|()| Value::Null);
    };
    ensure!((0.0..=spec.duration).contains(&a.t), "t must be between 0 and {}", spec.duration);
    let (from, to) = (a.from.unwrap_or(p.min), a.to.unwrap_or(p.max));
    ensure!(p.min <= from && from < to && to <= p.max, "the range must lie inside {} to {}", p.min, p.max);
    let n = a.points.unwrap_or(21).clamp(2, MAX_POINTS);
    let (mut points, mut worst, mut unit) = (vec![], 0.0f64, String::new());
    for i in 0..n {
        let x = from + (to - from) * i as f64 / (n - 1) as f64;
        let mut params = a.params.clone();
        params.insert(a.slider.clone(), x);
        let s = gp_sim::sample(source, &params, a.t).map_err(|e| anyhow!(e))?;
        let Some(r) = s.readouts.iter().find(|r| r.label == a.reading) else {
            let all: Vec<_> = s.readouts.iter().map(|r| r.label.as_str()).collect();
            bail!("no reading {:?}. This scene has: {}", a.reading, all.join(", "));
        };
        unit.clone_from(&r.unit);
        points.push([x, r.value]);
        worst = worst.max(s.worst_law);
    }
    Ok(
        json!({"scene": spec.id, "t": a.t, "x": {"slider": p.id, "unit": p.unit}, "y": {"reading": a.reading, "unit": unit}, "points": points, "worst_law": worst}),
    )
}

fn calculate(a: &Formula) -> Result<Value> {
    let steps = gp_sim::dsl::calculate(&a.formula).map_err(|e| anyhow!(e))?;
    let named: serde_json::Map<String, Value> =
        steps.iter().filter(|(n, _)| !n.is_empty()).map(|(n, v)| (n.clone(), json!(v))).collect();
    let mut out = json!({"value": steps.last().map(|s| s.1)});
    if !named.is_empty() {
        out["steps"] = named.into();
    }
    Ok(out)
}

fn judge(a: Which) -> Result<Value> {
    let source = a.source()?;
    let c = source.open(&Params::new()).map_err(|e| anyhow!(e))?.0.challenge.context("this scene has no question")?;
    let v = gp_sim::judge(source, &c).map_err(|e| anyhow!(e))?;
    Ok(
        json!({"ask": c.ask, "right": c.options[v.right].text, "reading": c.reading, "before": v.before, "after": v.after, "unit": v.unit, "why": c.why}),
    )
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The lines from a declaration to the next one, without trailing docstrings of the latter.
fn excerpt(text: &str, d: &Decl, all: &[Decl]) -> String {
    let start = d.line.saturating_sub(1) as usize;
    let end = all.iter().map(|o| o.line.saturating_sub(1) as usize).filter(|l| *l > start).min().unwrap_or(usize::MAX);
    let lines: Vec<&str> = text.lines().skip(start).take((end - start).min(80)).collect();
    let body = lines.join("\n");
    body.split("\n\n").next().unwrap_or(&body).trim_end().to_owned()
}
