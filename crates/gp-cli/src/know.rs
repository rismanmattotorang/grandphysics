//! `gp know`: ask the knowledge graph, and check it.

use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use gp_know::{Kind, Knowledge, Query};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum Know {
    /// Find what answers a question in plain words: theorems, sections, scenes and concepts, each with its source.
    Ask {
        #[arg(required = true)]
        question: Vec<String>,
        /// The scene that is open, for questions about "this".
        #[arg(long)]
        scene: Option<String>,
        #[arg(long, default_value_t = 8)]
        limit: usize,
        /// The most characters to return, for a model with a small context.
        #[arg(long, default_value_t = 6000)]
        chars: usize,
        #[arg(long)]
        json: bool,
    },
    /// Show what a declaration, scene, section or concept is linked to, and where each link was seen.
    Related {
        /// An id from `gp know ask`, or the name of a declaration.
        id: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Show how two things are connected, step by step.
    Way { from: String, to: String },
    /// List what is not proved yet: statements with an incomplete proof, those that carry the most first, and the
    /// open tasks that the authors of the libraries wrote down.
    Open,
    /// Write the whole graph with its ontology, for other programs: json, turtle, jsonld, graphml, mermaid, nodes_csv
    /// or relations_csv.
    Export {
        format: String,
        /// The file to write. Without it, the graph goes to the terminal.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Count the graph, and read every link again in the file that it came from.
    Check {
        /// Also compare with an index that `lean/GPExport.lean` wrote.
        #[arg(long)]
        exact: Option<PathBuf>,
    },
}

/// PhysLib writes an open task as `TODO "..."` or as `informal_lemma name where`, which is a statement in words.
fn tasks(library: &gp_know::Library) -> Vec<String> {
    let mut out = vec![];
    for (root, index) in library.repos() {
        for m in index.modules.values() {
            let Ok(text) = std::fs::read_to_string(root.join(&m.path)) else { continue };
            for (n, line) in text.lines().enumerate() {
                let task = if let Some(rest) = line.strip_prefix("TODO \"") {
                    // The text may go on below, up to the closing quote.
                    let all = text.lines().skip(n + 1).take(12).fold(rest.to_owned(), |t, l| t + " " + l.trim());
                    all.split('"').next().unwrap_or(rest).to_owned()
                } else if let Some(rest) =
                    line.strip_prefix("informal_lemma ").or_else(|| line.strip_prefix("informal_definition "))
                {
                    format!("{}, stated in words only", rest.trim_end_matches("where").trim())
                } else {
                    continue;
                };
                out.push(format!("{task}  {}:{}", m.path, n + 1));
            }
        }
    }
    out
}

pub fn run(root: &Path, command: Know) -> Result<()> {
    let k = Knowledge::open(root)?;
    if k.library().is_empty() {
        eprintln!("No Lean library is cloned yet, so only scenes answer. Run `gp repo update`.");
    }
    match command {
        Know::Ask { question, scene, limit, chars, json } => {
            let q = Query { text: &question.join(" "), scene: scene.as_deref(), limit, max_chars: chars };
            let found = k.search(&q);
            if json {
                println!("{}", serde_json::to_string_pretty(&found)?);
                return Ok(());
            }
            for p in found {
                let line = p.line.map(|l| format!(":{l}")).unwrap_or_default();
                println!("{}  ({})\n  {}\n  {}{line}\n", p.id, p.why, p.text.replace('\n', "\n  "), p.source);
            }
        }
        Know::Related { id, limit } => {
            let found = k.related(&id, limit).or_else(|| k.related(&format!("decl:{id}"), limit));
            for l in found.with_context(|| format!("nothing has the id {id:?}"))? {
                println!("{:<22} {}  [{}]", l.relation, l.id, l.shown_in);
            }
        }
        Know::Way { from, to } => {
            let id = |s: &str| {
                let full = format!("decl:{s}");
                let found = [s, &full].into_iter().find(|i| k.graph().get(i).is_some()).map(str::to_owned);
                found.with_context(|| format!("nothing has the id {s:?}"))
            };
            let (from, to) = (id(&from)?, id(&to)?);
            let way = k.way(&from, &to).with_context(|| format!("{from} and {to} are not connected"))?;
            println!("{from}");
            way.iter().for_each(|w| println!("  {:<22} {}  [{}]", w.relation, w.id, w.shown_in));
        }
        Know::Open => {
            let all = k.open_proofs();
            for o in &all {
                println!("{:>5} use it  {}  {}:{}", o.carries, o.name, o.source, o.line);
            }
            let tasks = tasks(k.library());
            tasks.iter().for_each(|t| println!("{t}"));
            println!("{} statements have no complete proof. The authors list {} open tasks.", all.len(), tasks.len());
        }
        Know::Export { format, out } => {
            let text = k.export().write(&format).with_context(|| {
                let all: Vec<_> = gp_know::FORMATS.iter().map(|f| f.0).collect();
                format!("{format:?} is not one of {}", all.join(", "))
            })?;
            match out {
                Some(file) => std::fs::write(&file, text).with_context(|| file.display().to_string())?,
                None => println!("{text}"),
            }
        }
        Know::Check { exact } => {
            let g = k.graph();
            for kind in [Kind::Declaration, Kind::Doc, Kind::Scene, Kind::Concept] {
                println!("{:>8} {}s", g.nodes.iter().filter(|n| n.kind == kind).count(), kind.name());
            }
            let mut links = BTreeMap::new();
            g.edges.iter().for_each(|e| *links.entry(e.relation.words().0).or_insert(0usize) += 1);
            links.iter().for_each(|(name, n)| println!("{n:>8} {name}"));
            if let Some(file) = exact {
                let [both, ours, theirs] = k.compare(&crate::read_index(&file)?);
                let share = |n: usize, of: usize| 100.0 * n as f64 / of.max(1) as f64;
                println!(
                    "uses: {both} links are in the text and in the compiled library, {ours} only in the text, {theirs} only \
                     compiled. {:.1} % of the links read from text are right, and they are {:.1} % of all.",
                    share(both, both + ours),
                    share(both, both + theirs)
                );
            }
            let (all, wrong) = k.audit();
            wrong.iter().take(20).for_each(|w| println!("  FAIL {w}"));
            ensure!(wrong.is_empty(), "{} of {all} links do not hold", wrong.len());
            println!("All {all} links were found again in their files.");
        }
    }
    Ok(())
}
