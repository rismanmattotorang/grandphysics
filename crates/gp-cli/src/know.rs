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
    /// Show how two things are connected, such as `gp know way scene:orbit scene:planck`.
    Way { from: String, to: String },
    /// List statements whose proof has a gap, those that other declarations stand on first.
    Open {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Write the graph with its ontology for other tools, such as Gephi, Neo4j or a store for RDF.
    Export {
        /// json, turtle, jsonld, graphml, mermaid, nodes_csv or relations_csv.
        format: String,
        /// The file to write.
        out: PathBuf,
    },
    /// Count the graph, and read every link again in the file that it came from.
    Check {
        /// Also compare with an index that `lean/GPExport.lean` wrote.
        #[arg(long)]
        exact: Option<PathBuf>,
    },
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
            // The name of a declaration is enough, as in `related`.
            let id = |s: &str| match k.graph().get(s) {
                Some(_) => Ok(s.to_owned()),
                None => {
                    let full = format!("decl:{s}");
                    k.graph().get(&full).map(|_| full).with_context(|| format!("nothing has the id {s:?}"))
                }
            };
            let (from, to) = (id(&from)?, id(&to)?);
            println!("{from}");
            for w in k.way(&from, &to).context("no links connect the two")? {
                println!("  {:<22} {}  [{}]", w.relation, w.id, w.shown_in);
            }
        }
        Know::Open { limit } => {
            let all = k.open_proofs();
            println!("{} statements have a proof with a gap.", all.len());
            for o in all.iter().take(limit) {
                println!("{:>6} stand on {}  [{}:{}]", o.carries, o.name, o.source, o.line);
            }
        }
        Know::Export { format, out } => {
            let g = k.export();
            let wrong = g.validate();
            ensure!(wrong.is_empty(), "the graph does not fit its ontology: {}", wrong[0].message);
            let names: Vec<_> = gp_graph::FORMATS.iter().map(|f| f.0).collect();
            let text = g.write(&format).with_context(|| format!("the formats are {}", names.join(", ")))?;
            std::fs::write(&out, text)?;
            println!("{} things and {} links are in {}.", g.things.len(), g.links.len(), out.display());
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
