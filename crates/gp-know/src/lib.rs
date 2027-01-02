//! What the assistant knows: a graph of declarations, sections, scenes and physics concepts, and search over it.
//!
//! Everything is built by rule from files on this machine when the program starts. There is no model to run, no
//! database and no network. `docs/knowledge.md` has the design and the measurements.

mod concepts;
mod graph;
mod library;
mod links;
mod map;
mod meaning;
mod search;
mod terms;

pub use gp_graph::FORMATS;
pub use graph::{Edge, Graph, Kind, Node, Relation};
pub use library::Library;
pub use map::{Group, Map, Open, Way};
pub use search::Settings;

use graph::squash;
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;

/// Something to read and to cite.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Passage {
    /// Stable, so that an answer can cite it: `decl:…`, `doc:…`, `scene:…` or `concept:…`.
    pub id: String,
    /// `declaration`, `doc`, `scene` or `concept`.
    pub kind: String,
    pub title: String,
    pub text: String,
    /// The file in its library, `scene <id>`, or the address of a concept.
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub score: f32,
    /// One short line on what led here.
    pub why: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Query<'a> {
    pub text: &'a str,
    /// The scene that the learner has open.
    pub scene: Option<&'a str>,
    pub limit: usize,
    /// A hard limit on the characters of all passages together.
    pub max_chars: usize,
}

/// A neighbour in the graph.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Link {
    /// How the link reads, such as `uses` or `drawn by`.
    pub relation: &'static str,
    pub id: String,
    pub kind: Kind,
    pub title: String,
    /// The file and line that show the link, or the address of the concept scheme.
    pub shown_in: String,
}

/// Something to go to next, and the link that leads there.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub why: String,
}

pub struct Knowledge {
    library: Arc<Library>,
    graph: Graph,
    terms: terms::Terms,
    finder: concepts::Finder,
    meaning: meaning::Meaning,
    search: search::Search,
}

impl Knowledge {
    /// Reads the libraries of a project folder. Without any, the scenes still answer.
    pub fn open(root: &Path) -> anyhow::Result<Self> {
        Ok(Self::new(Arc::new(Library::load(&[root.to_owned()]))))
    }

    pub fn new(library: Arc<Library>) -> Self {
        let (terms, meaning) = (terms::Terms::default(), meaning::Meaning::default());
        let finder = concepts::Finder::new(&concepts::all());
        let graph = Graph::build(&library, &gp_sim::catalog(), &finder);
        let search = search::Search::new(&graph, &terms, &meaning);
        Self { library, graph, terms, finder, meaning, search }
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub fn search(&self, q: &Query) -> Vec<Passage> {
        self.search_with(q, &Settings::default())
    }

    /// The same with other settings, for measurements.
    pub fn search_with(&self, q: &Query, set: &Settings) -> Vec<Passage> {
        let scene = q.scene.and_then(|s| self.graph.get(&format!("scene:{s}")));
        let named = self.concepts_in(q.text);
        let ranked = self.search.rank(
            &self.graph,
            &self.terms,
            &self.meaning,
            &search::Ask { text: q.text, scene, named: &named },
            set,
        );
        let asked = self.terms.of(q.text);
        let mut out: Vec<Passage> = vec![];
        let mut left = q.max_chars;
        for (k, &(n, score)) in ranked.iter().take(q.limit * 3).enumerate() {
            if out.len() == q.limit {
                break;
            }
            let why = self.why(n, &asked, scene, &ranked[..k]);
            // One long passage must not push out all others, and a small budget must still hold one.
            let share = left.min((q.max_chars / 3).max(400));
            if let Some(p) = self.passage(n, score, why, share) {
                left -= cost(&p);
                out.push(p);
            }
        }
        out
    }

    /// The concepts of the graph that a text names.
    pub fn concepts_in(&self, text: &str) -> Vec<u32> {
        self.finder.find(text).iter().filter_map(|m| self.graph.concept(m.concept)).collect()
    }

    /// One passage by its id, as `search` shows it.
    pub fn get(&self, id: &str, max_chars: usize) -> Option<Passage> {
        self.passage(self.graph.get(id)?, 1.0, String::new(), max_chars)
    }

    /// The names of the declarations that use one, the most used of them first.
    pub fn users(&self, name: &str) -> Vec<&str> {
        let Some(node) = self.graph.get(&format!("decl:{name}")) else { return vec![] };
        let mut found: Vec<u32> = self
            .graph
            .around(node)
            .filter(|(other, e, first)| {
                !first && e.relation == Relation::Uses && !self.graph.nodes[*other as usize].minor
            })
            .map(|(other, ..)| other)
            .collect();
        found.sort_by_key(|&n| (std::cmp::Reverse(self.graph.degree(n)), n));
        found.into_iter().map(|n| self.graph.nodes[n as usize].title.as_str()).collect()
    }

    /// The concepts that a thing is about, the most special first.
    pub fn concepts_of(&self, id: &str) -> Vec<&Node> {
        let Some(node) = self.graph.get(id) else { return vec![] };
        let about = self.graph.around(node).filter(|(_, e, first)| *first && e.relation == Relation::About);
        let mut found: Vec<u32> = about.map(|(other, ..)| other).collect();
        found.sort_by_key(|&n| (self.graph.degree(n), n));
        found.into_iter().map(|n| &self.graph.nodes[n as usize]).collect()
    }

    /// The neighbours of a thing, the most telling first. `None` when nothing has this id.
    pub fn related(&self, id: &str, limit: usize) -> Option<Vec<Link>> {
        let node = self.graph.get(id)?;
        let mut links: Vec<_> =
            self.graph.around(node).filter(|(other, ..)| !self.graph.nodes[*other as usize].minor).collect();
        // Scenes first, then concepts and uses. Of equals, the more special one.
        let order = |r: Relation| match r {
            Relation::Draws | Relation::Checks => 0,
            Relation::About => 1,
            Relation::Uses => 2,
            _ => 3,
        };
        links.sort_by_key(|(other, e, first)| (order(e.relation), !first, self.graph.degree(*other), *other));
        // Each relation gets its turn, so that fifty users do not hide the one definition.
        let mut turn: Vec<(usize, usize)> = vec![];
        let mut seen = std::collections::HashMap::new();
        for (i, (_, e, first)) in links.iter().enumerate() {
            let k = seen.entry((e.relation, *first)).or_insert(0usize);
            turn.push((*k / 3, i));
            *k += 1;
        }
        turn.sort_unstable();
        let mut chosen: Vec<usize> = turn.into_iter().take(limit).map(|t| t.1).collect();
        chosen.sort_unstable();
        Some(
            chosen
                .into_iter()
                .map(|i| {
                    let (other, e, first) = links[i];
                    let n = &self.graph.nodes[other as usize];
                    let words = e.relation.words();
                    Link {
                        relation: if first { words.0 } else { words.1 },
                        id: n.id.clone(),
                        kind: n.kind,
                        title: n.title.clone(),
                        shown_in: self.shown_in(e),
                    }
                })
                .collect(),
        )
    }

    /// What to read and to open after a scene, each with the step that leads there. Every step is a link of the graph:
    /// a declaration that the scene cites uses the thing, or the other way round, or both scenes rest on the same one.
    pub fn next(&self, scene: &str, limit: usize) -> Vec<Step> {
        let g = &self.graph;
        let Some(start) = g.get(&format!("scene:{scene}")) else { return vec![] };
        let is_cited = |r: Relation| matches!(r, Relation::Draws | Relation::Checks);
        let cited: Vec<u32> = g.around(start).filter(|(_, e, _)| is_cited(e.relation)).map(|(n, ..)| n).collect();
        // For each thing: how many steps lead there, and the first of them.
        let mut found: std::collections::HashMap<u32, (f32, String)> = Default::default();
        let mut add = |n: u32, weight: f32, why: &dyn Fn() -> String| {
            if n != start && !cited.contains(&n) {
                found.entry(n).or_insert_with(|| (0.0, why())).0 += weight;
            }
        };
        let short = |n: u32| g.nodes[n as usize].title.rsplit('.').next().unwrap_or_default();
        let scenes = |n: u32| g.around(n).filter(|(_, e, first)| !first && is_cited(e.relation)).map(|(s, ..)| s);
        for &c in &cited {
            for s in scenes(c) {
                add(s, 2.0, &|| format!("also cites {}", short(c)));
            }
            for (n, _, first) in g.around(c).filter(|(_, e, _)| e.relation == Relation::Uses) {
                // What everything uses says little about this scene.
                let weight = 1.0 / (2.0 + g.degree(n) as f32).ln();
                for s in scenes(n) {
                    add(s, weight, &|| format!("rests on {} too", short(if first { n } else { c })));
                }
                let node = &g.nodes[n as usize];
                if !node.minor {
                    let weight = if node.major { weight } else { weight / 2.0 };
                    add(n, weight, &|| format!("{} {}", if first { "used by" } else { "uses" }, short(c)));
                }
            }
        }
        for (concept, ..) in g.around(start).filter(|(_, e, first)| *first && e.relation == Relation::About) {
            for (s, ..) in g.around(concept).filter(|(s, ..)| g.nodes[*s as usize].kind == Kind::Scene) {
                let weight = 1.0 / (2.0 + g.degree(concept) as f32).ln();
                add(s, weight, &|| format!("is about {} too", g.nodes[concept as usize].title.to_lowercase()));
            }
        }
        let mut found: Vec<_> = found.into_iter().collect();
        found.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then(a.0.cmp(&b.0)));
        let (mut out, mut decls) = (vec![], vec![]);
        for (n, (_, why)) in found {
            let node = &g.nodes[n as usize];
            let step = Step { id: node.id.clone(), kind: node.kind, title: node.title.clone(), why };
            if node.kind == Kind::Scene { out.push(step) } else { decls.push(step) }
        }
        // Scenes first, but never so many that no theorem is left.
        out.truncate(limit.div_ceil(2));
        out.extend(decls);
        out.truncate(limit);
        out
    }

    /// Reads every link again in the file that it came from. Returns the number of links, and those that do not hold.
    pub fn audit(&self) -> (usize, Vec<String>) {
        let mut files = std::collections::HashMap::new();
        for (dir, ix) in self.library.repos() {
            for e in ix.modules.values() {
                let text = std::fs::read_to_string(dir.join(&e.path)).unwrap_or_default();
                files.entry(e.path.as_str()).or_insert_with(|| text.lines().map(str::to_owned).collect::<Vec<_>>());
            }
        }
        let holds = |e: &Edge| {
            let (from, to) = (&self.graph.nodes[e.from as usize], &self.graph.nodes[e.to as usize]);
            let (a, b) = e.relation.joins();
            let shown = match e.relation {
                Relation::Uses => {
                    let last = to.title.rsplit('.').next().unwrap_or("");
                    files[from.source.as_str()].get(e.line as usize - 1).is_some_and(|l| l.contains(last))
                }
                _ => true,
            };
            e.from != e.to && a.contains(&from.kind) && b.contains(&to.kind) && shown
        };
        let wrong = self.graph.edges.iter().filter(|e| !holds(e)).map(|e| {
            let title = |n: u32| &self.graph.nodes[n as usize].id;
            format!("{} {} {} in {}", title(e.from), e.relation.words().0, title(e.to), self.shown_in(e))
        });
        (self.graph.edges.len(), wrong.collect())
    }

    /// Compares the `uses` links with those of an index that `lean/GPExport.lean` wrote from compiled modules:
    /// links in both, links only read from the text, and links only in the compiled library.
    pub fn compare(&self, exact: &gp_lean::Index) -> [usize; 3] {
        let decls = || exact.modules.values().flat_map(|m| &m.decls);
        let id = |name: &str| self.graph.get(&format!("decl:{name}"));
        let compiled: std::collections::HashSet<u32> = decls().filter_map(|d| id(&d.name)).collect();
        let ours: std::collections::HashSet<(u32, u32)> = self
            .graph
            .edges
            .iter()
            .filter(|e| e.relation == Relation::Uses && compiled.contains(&e.from) && compiled.contains(&e.to))
            .map(|e| (e.from, e.to))
            .collect();
        let theirs: std::collections::HashSet<(u32, u32)> = decls()
            .filter_map(|d| Some((id(&d.name)?, &d.uses)))
            .flat_map(|(from, uses)| uses.iter().filter_map(move |u| Some((from, id(u)?))))
            .filter(|(a, b)| a != b)
            .collect();
        let both = ours.intersection(&theirs).count();
        [both, ours.len() - both, theirs.len() - both]
    }

    fn shown_in(&self, e: &Edge) -> String {
        let from = &self.graph.nodes[e.from as usize];
        if e.line > 0 { format!("{}:{}", from.source, e.line) } else { from.source.clone() }
    }

    /// What led to a result: words it shares with the question, or a link to a better result, or its meaning.
    fn why(&self, n: u32, asked: &[String], scene: Option<u32>, better: &[(u32, f32)]) -> String {
        let node = &self.graph.nodes[n as usize];
        for (other, e, first) in self.graph.around(n) {
            if Some(other) == scene
                || (node.kind == Kind::Scene || self.graph.nodes[other as usize].kind == Kind::Scene)
                    && better.iter().take(8).any(|b| b.0 == other)
            {
                let words = e.relation.words();
                let title: String = self.graph.nodes[other as usize].title.chars().take(60).collect();
                return format!("{} {title}", if first { words.0 } else { words.1 });
            }
        }
        let mut shared: Vec<&str> = vec![];
        for text in [&node.title, &node.text, &node.place, &node.detail] {
            for (_, w) in terms::words(text) {
                let stem = self.terms.stem(w);
                if asked.contains(&stem) && !shared.iter().any(|s| self.terms.stem(s) == stem) {
                    shared.push(w);
                }
            }
        }
        shared.truncate(4);
        if !shared.is_empty() {
            return format!("names {}", shared.join(", "));
        }
        let near = self.graph.around(n).find(|(o, ..)| better.iter().take(5).any(|b| b.0 == *o));
        near.map_or("close in meaning".into(), |(other, e, first)| {
            let words = e.relation.words();
            let title: String = self.graph.nodes[other as usize].title.chars().take(60).collect();
            format!("{} {title}", if first { words.0 } else { words.1 })
        })
    }

    fn passage(&self, n: u32, score: f32, why: String, budget: usize) -> Option<Passage> {
        let node = &self.graph.nodes[n as usize];
        let mut p = Passage {
            id: node.id.clone(),
            kind: node.kind.name().into(),
            title: node.title.clone(),
            text: String::new(),
            source: node.source.clone(),
            line: node.line,
            score,
            why,
        };
        let room = budget.checked_sub(cost(&p))?;
        let text = match node.kind {
            Kind::Declaration => {
                let note = if node.open { "The proof is not complete. " } else { "" };
                let about = if node.text.is_empty() { &node.place } else { &node.text };
                let about = whole(&format!("{note}{}", squash(about)), room * 2 / 3);
                let statement = clip(&node.detail, room.saturating_sub(about.chars().count() + 1).min(400));
                format!("{about}\n{statement}")
            }
            Kind::Concept => {
                let mut parts = vec![];
                if !node.detail.is_empty() {
                    parts.push(format!("Also called {}.", node.detail));
                }
                if !node.place.is_empty() {
                    parts.push(format!("Belongs to {}.", node.place));
                }
                let about = |kind: Kind| -> Vec<&str> {
                    let texts = self.graph.around(n).filter(|(_, e, _)| e.relation == Relation::About);
                    texts
                        .map(|(o, ..)| &self.graph.nodes[o as usize])
                        .filter(|o| o.kind == kind && !o.minor)
                        .map(|o| o.title.as_str())
                        .collect()
                };
                for (word, kind) in
                    [("Scenes", Kind::Scene), ("Explained in", Kind::Doc), ("Declarations", Kind::Declaration)]
                {
                    let all = about(kind);
                    if !all.is_empty() {
                        parts.push(format!("{word} ({}): {}.", all.len(), all[..all.len().min(5)].join(", ")));
                    }
                }
                whole(&parts.join(" "), room)
            }
            Kind::Doc | Kind::Scene => whole(&squash(&node.text), room),
        };
        // A title alone answers nothing.
        if text.trim().is_empty() {
            return None;
        }
        p.text = text.trim().to_owned();
        Some(p)
    }
}

/// The characters that a passage takes from the budget.
fn cost(p: &Passage) -> usize {
    [&p.title, &p.text, &p.source, &p.why].iter().map(|s| s.chars().count()).sum()
}

/// As many whole sentences as fit, or the start of the first one.
fn whole(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_owned();
    }
    let cut = text.char_indices().nth(room).map_or(text.len(), |c| c.0);
    match text[..cut].rfind(". ") {
        Some(end) => text[..=end].to_owned(),
        None => clip(text, room),
    }
}

fn clip(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(room.saturating_sub(1)).collect();
    if room > 0 {
        s.push('…');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "/-!\n# The swing\n\nA swing with friction loses energy until it rests. This file proves how fast.\n-/\n\n\
        namespace Swing\n\n/-- The energy of a swing. -/\ndef energy (x : Nat) : Nat := x\n\n\
        /-- Friction only ever takes energy away. -/\ntheorem energy_falls (x : Nat) : energy x = x := rfl\n\n\
        /-- Nothing is known here yet. -/\ntheorem guess : energy 1 = 1 := by sorry\nend Swing\n";

    fn small(name: &str) -> Knowledge {
        let dir = std::env::temp_dir().join(format!("gp-know-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Lib/Mechanics")).unwrap();
        std::fs::write(dir.join("lakefile.toml"), "name = \"lib\"\n").unwrap();
        std::fs::write(dir.join("Lib/Mechanics/Swing.lean"), FILE).unwrap();
        let k = Knowledge::open(&dir).unwrap();
        assert_eq!(k.audit().1, Vec::<String>::new());
        std::fs::remove_dir_all(&dir).unwrap();
        k
    }

    fn ask<'a>(text: &'a str, scene: Option<&'a str>, max_chars: usize) -> Query<'a> {
        Query { text, scene, limit: 6, max_chars }
    }

    #[test]
    fn an_answer_names_its_source_and_its_reason() {
        let k = small("answer");
        let found = k.search(&ask("does friction take energy from a swing", None, 4000));
        let p = found.iter().find(|p| p.id == "decl:Swing.energy_falls").unwrap();
        assert_eq!((p.source.as_str(), p.line), ("Lib/Mechanics/Swing.lean", Some(13)));
        assert!(p.text.contains("Friction only ever takes energy away.") && p.text.contains("theorem"), "{p:?}");
        assert!(p.why.starts_with("names "), "{}", p.why);
        assert!(found.iter().any(|p| p.kind == "scene"), "no scene among {found:?}");
        let open = k.get("decl:Swing.guess", 500).unwrap();
        assert!(open.text.starts_with("The proof is not complete."), "{}", open.text);
    }

    #[test]
    fn the_budget_is_never_exceeded() {
        let k = small("budget");
        for question in ["friction", "energy of a swing", "what is light", "∀", "", "show a pendulum"] {
            for max in [0, 1, 50, 200, 700, 3000] {
                let found = k.search(&ask(question, Some("damped-oscillator"), max));
                let used: usize = found.iter().map(cost).sum();
                assert!(used <= max, "{question:?} used {used} of {max}");
                assert!(found.len() <= 6);
            }
        }
    }

    #[test]
    fn the_open_scene_is_what_this_means() {
        let k = small("scene");
        let found = k.search(&ask("why does this happen", Some("blackbody"), 4000));
        assert_eq!(found[0].id, "scene:blackbody", "{found:?}");
        assert!(k.search(&ask("why does this", None, 4000)).is_empty());
        // A question about another scene finds that one, and not the open one.
        let found = k.search(&ask("A qubit loses its memory", Some("blackbody"), 4000));
        assert_eq!(found[0].id, "scene:fading-qubit");
        assert!(found.iter().all(|p| p.id != "scene:blackbody"), "{found:?}");
        // Another question is not about the stage.
        let found = k.search(&ask("friction of a swing", Some("blackbody"), 4000));
        assert!(found[0].id.contains("wing"), "{found:?}");
    }

    #[test]
    fn the_next_steps_follow_from_links() {
        let k = small("next");
        let steps = k.next("fading-qubit", 6);
        assert!(!steps.is_empty() && steps.len() <= 6);
        assert!(steps.iter().all(|s| s.id != "scene:fading-qubit" && !s.why.is_empty()), "{steps:?}");
        let users = k.users("Swing.energy");
        assert_eq!(users, ["Swing.energy_falls", "Swing.guess"]);
    }

    #[test]
    fn neighbours_say_where_the_link_was_seen() {
        let k = small("links");
        let links = k.related("decl:Swing.energy", 20).unwrap();
        let used = links.iter().find(|l| l.id == "decl:Swing.energy_falls").unwrap();
        assert_eq!((used.relation, used.shown_in.as_str()), ("used by", "Lib/Mechanics/Swing.lean:13"));
        assert!(links.iter().any(|l| l.relation == "part of"), "{links:?}");
        assert!(k.related("decl:nothing", 5).is_none());
    }

    #[test]
    fn scenes_answer_without_a_library() {
        let k = Knowledge::new(Arc::new(Library::default()));
        let found = k.search(&ask("show me a pendulum", None, 3000));
        assert_eq!(found[0].id, "scene:simple-pendulum");
        fn shared<T: Send + Sync>(_: &T) {}
        shared(&k);
    }

    #[test]
    fn ids_are_unique_and_questions_have_answers_in_the_scenes() {
        let k = small("ids");
        let mut seen = std::collections::HashSet::new();
        assert!(k.graph.nodes.iter().all(|n| seen.insert(&n.id)));
        #[derive(serde::Deserialize)]
        struct Q {
            gold: Vec<String>,
        }
        let set: Vec<Q> = serde_json::from_str(include_str!("../eval/questions.json")).unwrap();
        for g in set.iter().flat_map(|q| &q.gold).filter(|g| g.starts_with("scene:")) {
            assert!(k.graph.get(g).is_some(), "{g} is no scene");
        }
    }
}
