//! The graph: what there is, how it hangs together, and where each link comes from.
//!
//! Every link is found by rule in a file, never written by a model, and keeps the line that it was found on.

use crate::Library;
use crate::concepts::{self, Concept, Finder};
use crate::links::{Names, of_file};
use gp_scene::{Role, SceneSpec};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Declaration,
    /// A section of a Lean file, explained by its author.
    Doc,
    Scene,
    Concept,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Declaration => "declaration",
            Kind::Doc => "doc",
            Kind::Scene => "scene",
            Kind::Concept => "concept",
        }
    }
}

/// The relations, with what each may join. `tests::every_link_fits_the_ontology` checks the whole graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// The text of a declaration names another one.
    Uses,
    /// A scene simulates a definition.
    Draws,
    /// A scene measures itself against a theorem.
    Checks,
    /// A declaration stands in the section that a note explains.
    PartOf,
    /// A text contains a name of a concept.
    About,
    /// A concept belongs to a wider one.
    Broader,
    /// Two concepts that their authors list together.
    Related,
}

impl Relation {
    /// In the order of the enum, each with what it means.
    pub const ALL: [(Self, &'static str); 7] = [
        (Relation::Uses, "The text of a declaration names another one"),
        (Relation::Draws, "A scene simulates a definition"),
        (Relation::Checks, "A scene measures itself against a theorem"),
        (Relation::PartOf, "A declaration stands in the section that a note explains"),
        (Relation::About, "A text contains a name of a concept"),
        (Relation::Broader, "A concept belongs to a wider one"),
        (Relation::Related, "Two concepts that their authors list together"),
    ];

    pub fn name(self) -> &'static str {
        ["uses", "draws", "checks", "part_of", "about", "broader", "related"][self as usize]
    }

    pub fn joins(self) -> (&'static [Kind], &'static [Kind]) {
        use Kind::*;
        match self {
            Relation::Uses => (&[Declaration], &[Declaration]),
            Relation::Draws | Relation::Checks => (&[Scene], &[Declaration]),
            Relation::PartOf => (&[Declaration], &[Doc]),
            Relation::About => (&[Declaration, Doc, Scene], &[Concept]),
            Relation::Broader | Relation::Related => (&[Concept], &[Concept]),
        }
    }

    /// A scene chose the declaration.
    pub fn is_cited(self) -> bool {
        matches!(self, Relation::Draws | Relation::Checks)
    }

    /// How the link reads from its first end, and from its second.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Relation::Uses => ("uses", "used by"),
            Relation::Draws => ("draws", "drawn by"),
            Relation::Checks => ("checks itself against", "checked by"),
            Relation::PartOf => ("part of", "contains"),
            Relation::About => ("is about", "topic of"),
            Relation::Broader => ("is a kind of", "includes"),
            Relation::Related => ("is related to", "is related to"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    /// Stable, so that an answer can cite it: `decl:…`, `doc:…`, `scene:…` or `concept:…`.
    pub id: String,
    pub kind: Kind,
    pub title: String,
    /// The explanation that its author wrote.
    pub text: String,
    /// The statement of a declaration, or what else names the thing.
    pub detail: String,
    /// Headings above a declaration, or the folder of a file.
    pub place: String,
    /// A file of the library, `scene <id>`, or the address of a concept.
    pub source: String,
    pub line: Option<u32>,
    /// A proof that is not complete.
    pub open: bool,
    /// An instance, a private helper or a tool for Lean, which seldom answers a question.
    pub minor: bool,
    /// A definition, a structure or a named theorem, rather than a step on the way.
    pub major: bool,
    /// A scene draws it or checks itself against it.
    pub chosen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Edge {
    pub from: u32,
    pub to: u32,
    pub relation: Relation,
    /// The line of `from`'s file that shows the link.
    pub line: u32,
}

#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    by_id: HashMap<String, u32>,
    /// The nodes of the concepts, by their place in the table.
    concepts: HashMap<u32, u32>,
    /// The links at each node: the other end, the number of the link, and whether the node is its first end.
    at: Vec<Vec<(u32, u32, bool)>>,
}

/// What one file adds: notes as `(line, title, text)`, and the links of its declarations.
struct File {
    notes: Vec<(u32, String, String)>,
    uses: Vec<Vec<crate::links::Use>>,
}

fn slug(s: &str) -> String {
    let words: Vec<String> =
        s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    words.join("-")
}

/// The first heading of a note, and the rest without links to other papers.
fn split_note(text: &str) -> (String, String) {
    let heading = text.lines().find_map(|l| l.trim_start().strip_prefix('#'));
    let title = heading.map(|h| h.trim_matches(|c| c == '#' || c == ' ').to_owned()).unwrap_or_default();
    let mut body: Vec<&str> = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if line.trim_start().starts_with('#') {
            // Tables of contents and references name many things and explain none of them.
            let h = line.to_lowercase();
            if ["reference", "table of content", "todo"].iter().any(|w| h.contains(w)) {
                break;
            }
            continue;
        }
        body.push(line.trim());
    }
    (title, body.join("\n"))
}

pub fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Graph {
    pub fn build(library: &Library, scenes: &[SceneSpec], finder: &Finder) -> Self {
        let mut g = Self::default();
        let modules: Vec<(&Path, &str, &gp_lean::ModuleEntry)> =
            library.repos().flat_map(|(dir, ix)| ix.modules.iter().map(move |(m, e)| (dir, m.as_str(), e))).collect();

        // Declarations first, so that their numbers are known to every file.
        let mut ids: Vec<Vec<u32>> = vec![];
        let mut named: Vec<(&str, u32)> = vec![];
        for (_, module, e) in &modules {
            let first = g.nodes.len() as u32;
            for d in &e.decls {
                let id = g.nodes.len() as u32;
                // A name can occur twice when two libraries share it. The first one keeps it.
                let n = g.by_id.contains_key(&format!("decl:{}", d.name));
                g.push(Node {
                    id: if n { format!("decl:{}@{}:{}", d.name, e.path, d.line) } else { format!("decl:{}", d.name) },
                    kind: Kind::Declaration,
                    title: d.name.clone(),
                    text: d.doc.clone().unwrap_or_default(),
                    detail: format!("{} {}", kind_word(d.kind), squash(&d.signature)),
                    place: String::new(),
                    source: e.path.clone(),
                    line: Some(d.line),
                    open: d.sorry,
                    minor: d.private || d.kind == gp_lean::DeclKind::Instance || is_tool(module),
                    major: !matches!(d.kind, gp_lean::DeclKind::Lemma | gp_lean::DeclKind::Instance),
                    chosen: false,
                });
                named.push((&d.name, id));
            }
            ids.push((first..g.nodes.len() as u32).collect());
        }
        let names = Names::new(named.iter().copied());
        let files: Vec<File> = modules
            .par_iter()
            .zip(&ids)
            .map(|((dir, _, e), ids)| {
                let text = std::fs::read_to_string(dir.join(&e.path)).unwrap_or_default();
                let notes = gp_lean::notes(&text)
                    .into_iter()
                    .map(|n| {
                        let (title, body) = split_note(&n.text);
                        (n.line, title, body)
                    })
                    .collect();
                File { notes, uses: of_file(&text, &e.decls, ids, &names) }
            })
            .collect();

        for (((_, module, e), ids), file) in modules.iter().zip(&ids).zip(files) {
            let mut sections = vec![];
            for (line, title, body) in &file.notes {
                let mut node = None;
                if body.chars().count() >= 60 {
                    let base = format!("doc:{module}#{}", slug(title));
                    let mut id = base.clone();
                    let mut k = 2;
                    while g.by_id.contains_key(&id) {
                        id = format!("{base}-{k}");
                        k += 1;
                    }
                    node = Some(g.push(Node {
                        id,
                        kind: Kind::Doc,
                        title: if title.is_empty() { (*module).to_owned() } else { title.clone() },
                        text: body.clone(),
                        detail: String::new(),
                        place: module.replace('.', " "),
                        source: e.path.clone(),
                        line: Some(*line),
                        open: false,
                        minor: false,
                        major: false,
                        chosen: false,
                    }));
                }
                sections.push((*line, title.as_str(), node));
            }
            let head = sections.first().map_or("", |s| s.1);
            for ((d, &id), uses) in e.decls.iter().zip(ids).zip(&file.uses) {
                let above = sections.iter().rev().find(|s| s.0 <= d.line);
                let section = above.map_or("", |s| s.1);
                g.nodes[id as usize].place =
                    if section == head { head.to_owned() } else { format!("{head}. {section}") };
                if let Some(doc) = sections.iter().rev().filter(|s| s.0 <= d.line).find_map(|s| s.2) {
                    g.edges.push(Edge { from: id, to: doc, relation: Relation::PartOf, line: d.line });
                }
                g.edges.extend(uses.iter().map(|u| Edge {
                    from: id,
                    to: u.target,
                    relation: Relation::Uses,
                    line: u.line,
                }));
            }
        }

        for s in scenes {
            let mut text = vec![s.idea.clone()];
            text.extend(s.explore.iter().cloned());
            text.extend(s.challenge.iter().map(|c| c.ask.clone()));
            let id = g.push(Node {
                id: format!("scene:{}", s.id),
                kind: Kind::Scene,
                title: s.title.clone(),
                text: text.join("\n"),
                detail: s
                    .params
                    .iter()
                    .map(|p| p.label.as_str())
                    .chain(s.lean.iter().map(|l| l.note.as_str()))
                    .collect::<Vec<_>>()
                    .join(". "),
                place: String::new(),
                source: format!("scene {}", s.id),
                line: None,
                open: false,
                minor: false,
                major: false,
                chosen: false,
            });
            let mut cited = vec![];
            for l in &s.lean {
                if let Some(&to) = g.by_id.get(&format!("decl:{}", l.name)) {
                    let d = &g.nodes[to as usize];
                    cited.push(format!("{}. {}", d.title, d.text));
                    g.nodes[to as usize].chosen = true;
                    let relation = if l.role == Role::Defines { Relation::Draws } else { Relation::Checks };
                    g.edges.push(Edge { from: id, to, relation, line: 0 });
                }
            }
            // A scene is found by the words of the theorems that it stands on.
            g.nodes[id as usize].place = cited.join("\n");
        }
        g.add_concepts(&concepts::all(), finder);
        g.finish();
        g
    }

    fn push(&mut self, node: Node) -> u32 {
        let id = self.nodes.len() as u32;
        self.by_id.insert(node.id.clone(), id);
        self.nodes.push(node);
        id
    }

    /// Adds the concepts that some text names, and the wider ones above them.
    fn add_concepts(&mut self, all: &[Concept], finder: &Finder) {
        // A statement names concepts only by accident, such as a variable called `field`, so it is left out.
        let found: Vec<Vec<u32>> = self
            .nodes
            .par_iter()
            .map(|n| {
                let text = format!("{}\n{}\n{}", n.title, n.text, if n.kind == Kind::Scene { &n.detail } else { "" });
                finder.find(&text).into_iter().map(|m| m.concept).collect()
            })
            .collect();
        let mut count = vec![0usize; all.len()];
        found.iter().flatten().for_each(|&c| count[c as usize] += 1);
        // A name in more than one text of fifty, such as `Energy`, tells nothing apart.
        let limit = (self.nodes.len() / 50).max(20);
        let mut wanted: HashSet<u32> =
            (0..all.len() as u32).filter(|&c| (1..=limit).contains(&count[c as usize])).collect();
        let named = wanted.clone();
        let mut next: Vec<u32> = wanted.iter().copied().collect();
        while let Some(c) = next.pop() {
            next.extend(all[c as usize].broader.iter().copied().filter(|&b| wanted.insert(b)));
        }
        let mut wanted: Vec<u32> = wanted.into_iter().collect();
        wanted.sort_unstable();
        let mut at = HashMap::new();
        for c in wanted {
            let concept = &all[c as usize];
            let mut id = format!("concept:{}", slug(concept.label));
            if self.by_id.contains_key(&id) {
                id = format!("{id}-{}", &concept.doi[..8]);
            }
            let id = self.push(Node {
                id,
                kind: Kind::Concept,
                title: concept.label.to_owned(),
                text: String::new(),
                detail: concept.other.join(", "),
                place: concept.broader.iter().map(|&b| all[b as usize].label).collect::<Vec<_>>().join(", "),
                source: format!("https://doi.org/10.29172/{}", concept.doi),
                line: None,
                open: false,
                // A concept that no text names only orders the ones below it.
                minor: !named.contains(&c),
                major: false,
                chosen: false,
            });
            at.insert(c, id);
            self.concepts.insert(c, id);
        }
        for (from, concepts) in found.iter().enumerate() {
            let line = self.nodes[from].line.unwrap_or(0);
            for c in concepts.iter().filter(|c| named.contains(c)) {
                self.edges.push(Edge { from: from as u32, to: at[c], relation: Relation::About, line });
            }
        }
        let mut pairs: Vec<(u32, u32, Relation)> = vec![];
        for (&c, &from) in &at {
            let concept = &all[c as usize];
            pairs.extend(concept.broader.iter().filter_map(|b| Some((from, *at.get(b)?, Relation::Broader))));
            // The list names each pair from both sides. One link is enough.
            pairs.extend(
                concept
                    .related
                    .iter()
                    .filter_map(|r| Some((from, *at.get(r)?, Relation::Related)))
                    .filter(|p| p.0 < p.1),
            );
        }
        pairs.sort_unstable_by_key(|p| (p.0, p.1));
        self.edges.extend(pairs.into_iter().map(|(from, to, relation)| Edge { from, to, relation, line: 0 }));
    }

    fn finish(&mut self) {
        self.at = vec![vec![]; self.nodes.len()];
        for (e, n) in self.edges.iter().zip(0..) {
            self.at[e.from as usize].push((e.to, n, true));
            self.at[e.to as usize].push((e.from, n, false));
        }
    }

    pub fn get(&self, id: &str) -> Option<u32> {
        self.by_id.get(id).copied()
    }

    pub fn concept(&self, row: u32) -> Option<u32> {
        self.concepts.get(&row).copied()
    }

    /// The links at a node: the other end, the link, and whether the node is its first end.
    pub fn around(&self, node: u32) -> impl Iterator<Item = (u32, &Edge, bool)> {
        self.at[node as usize].iter().map(|&(other, e, first)| (other, &self.edges[e as usize], first))
    }

    pub fn degree(&self, node: u32) -> usize {
        self.at[node as usize].len()
    }
}

/// Linters and syntax, which use the words of physics without its meaning.
fn is_tool(module: &str) -> bool {
    module.starts_with("scripts.") || module.split('.').nth(1) == Some("Meta")
}

fn kind_word(k: gp_lean::DeclKind) -> &'static str {
    use gp_lean::DeclKind::*;
    match k {
        Def => "def",
        Abbrev => "abbrev",
        Structure => "structure",
        Class => "class",
        Inductive => "inductive",
        Lemma => "lemma",
        Theorem => "theorem",
        Instance => "instance",
        Axiom => "axiom",
        Opaque => "opaque",
    }
}
