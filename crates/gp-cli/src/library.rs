//! Every declaration of every cloned library, sorted by area of physics, for reading in the player.

use anyhow::Result;
use gp_know::{Kind, Knowledge, Relation};
use gp_lean::{Decl, Index, ModuleEntry};
use gp_scene::SceneSpec;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub struct Area<'a> {
    pub repo: &'a str,
    /// Used in addresses and file names.
    pub id: String,
    pub title: String,
    pub modules: Vec<(&'a str, &'a ModuleEntry)>,
    /// Scenes that cite a declaration of this area.
    pub scenes: BTreeSet<&'a str>,
    /// Declarations that a scene cites.
    pub cited: BTreeSet<&'a str>,
}

impl Area<'_> {
    pub fn decls(&self) -> impl Iterator<Item = &Decl> {
        self.modules.iter().flat_map(|(_, e)| &e.decls)
    }
}

/// The name of the folder that tells what a module is about. PhysLib keeps reviewed modules in `Physlib`
/// and newer ones under the same folder names in `PhyslibAlpha`, so both land in one area.
fn title(module: &str) -> String {
    let parts: Vec<&str> = module.split('.').collect();
    let folder = match parts[..] {
        ["scripts", ..] | [_, "Meta", ..] => return "Tools for Lean".into(),
        ["QuantumInfo", ..] => return "Quantum information".into(),
        [_, folder, _, ..] => folder,
        _ => return "Overview".into(),
    };
    let mut words = String::new();
    let letters: Vec<char> = folder.chars().collect();
    for (i, c) in letters.iter().enumerate() {
        // A capital starts a word when a small letter stands beside it, so QFT stays whole.
        let small = |j: usize| letters.get(j).is_some_and(|c| c.is_lowercase());
        let starts = i > 0 && c.is_uppercase() && (small(i - 1) || small(i + 1));
        if starts {
            words.push(' ');
        }
        if starts && small(i + 1) { words.extend(c.to_lowercase()) } else { words.push(*c) }
    }
    words
}

/// Areas with the most declarations come first.
pub fn areas<'a>(indexes: &'a [Index], catalog: &'a [SceneSpec]) -> Vec<Area<'a>> {
    let mut by_name: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for s in catalog {
        for l in &s.lean {
            by_name.entry(&l.name).or_default().push(&s.id);
        }
    }
    let mut all = vec![];
    for (k, ix) in indexes.iter().enumerate() {
        let mut found: BTreeMap<String, Area> = BTreeMap::new();
        for (module, entry) in ix.modules.iter().filter(|(_, e)| !e.decls.is_empty()) {
            let title = title(module);
            let slug = title.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "-");
            let area = found.entry(slug.clone()).or_insert_with(|| Area {
                repo: &ix.repo,
                id: if k == 0 { slug } else { format!("{}-{slug}", ix.repo) },
                title,
                modules: vec![],
                scenes: BTreeSet::new(),
                cited: BTreeSet::new(),
            });
            area.modules.push((module, entry));
            for d in &entry.decls {
                if let Some(scenes) = by_name.get(d.name.as_str()) {
                    area.cited.insert(&d.name);
                    area.scenes.extend(scenes);
                }
            }
        }
        let mut found: Vec<_> = found.into_values().collect();
        found.sort_by_key(|a| std::cmp::Reverse(a.decls().count()));
        all.extend(found);
    }
    all
}

pub fn coverage(areas: &[Area]) {
    println!("{:<28} {:>7} {:>12} {:>6} {:>6}", "area", "modules", "declarations", "cited", "scenes");
    for a in areas {
        println!(
            "{:<28} {:>7} {:>12} {:>6} {:>6}",
            a.title,
            a.modules.len(),
            a.decls().count(),
            a.cited.len(),
            a.scenes.len()
        );
    }
    let sum = |f: &dyn Fn(&Area) -> usize| areas.iter().map(f).sum::<usize>();
    let drawn = areas.iter().filter(|a| !a.scenes.is_empty()).count();
    println!(
        "{} declarations in {} areas can be read in the player. Scenes cite {} of them, in {drawn} areas.",
        sum(&|a| a.decls().count()),
        areas.len(),
        sum(&|a| a.cited.len())
    );
}

/// Names of everything, small enough to search at once.
#[derive(Serialize)]
struct Listed<'a> {
    repo: &'a str,
    id: &'a str,
    title: &'a str,
    modules: Vec<Names<'a>>,
}

#[derive(Serialize)]
struct Names<'a> {
    module: &'a str,
    names: Vec<&'a str>,
    /// One letter for each name: `t` for a lemma or theorem, `d` for anything else.
    kinds: String,
}

/// Everything to read in one area, loaded when someone opens it.
#[derive(Serialize)]
struct Full<'a> {
    path: &'a str,
    /// The heading of the file and its first paragraph.
    about: String,
    /// Who wrote it, from the head of the file.
    authors: String,
    /// What the file says about its sections.
    notes: Vec<String>,
    /// The whole file, so that proofs can be read without a network.
    source: String,
    decls: Vec<Read<'a>>,
}

#[derive(Serialize)]
struct Read<'a> {
    #[serde(flatten)]
    decl: &'a Decl,
    /// The note that speaks for this declaration.
    #[serde(skip_serializing_if = "Option::is_none")]
    section: Option<usize>,
    /// Declarations that its statement mentions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    uses: Vec<&'a str>,
    /// Declarations that use it, in their statement or their proof. Only the first few.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    used_by: Vec<&'a str>,
    /// How many use it in all.
    #[serde(skip_serializing_if = "is_zero")]
    users: usize,
    /// Concepts that its name or its explanation contains, by the last part of their id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    topics: Vec<&'a str>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// A physics concept with everything that names it.
#[derive(Serialize)]
struct Topic<'a> {
    id: &'a str,
    title: &'a str,
    /// Its other names.
    also: &'a str,
    /// Where the concept is defined.
    address: &'a str,
    wider: Vec<&'a str>,
    names: Vec<&'a str>,
    scenes: Vec<&'a str>,
}

fn topics(know: &Knowledge) -> Vec<Topic<'_>> {
    let g = know.graph();
    let mut all = vec![];
    for (n, node) in (0..).zip(&g.nodes).filter(|(_, n)| n.kind == Kind::Concept && !n.minor) {
        let near = |relation: Relation, first: bool, kind: Kind, prefix: &str| -> Vec<&str> {
            g.around(n)
                .filter(|(_, e, f)| e.relation == relation && *f == first)
                .map(|(other, ..)| &g.nodes[other as usize])
                .filter(|o| o.kind == kind && !(o.minor && kind == Kind::Declaration))
                .filter_map(|o| o.id.strip_prefix(prefix))
                .collect()
        };
        let (names, scenes) = (
            near(Relation::About, false, Kind::Declaration, "decl:"),
            near(Relation::About, false, Kind::Scene, "scene:"),
        );
        if names.is_empty() && scenes.is_empty() {
            continue;
        }
        all.push(Topic {
            id: node.id.trim_start_matches("concept:"),
            title: &node.title,
            also: &node.detail,
            address: &node.source,
            wider: near(Relation::Broader, true, Kind::Concept, "concept:"),
            names,
            scenes,
        });
    }
    // A wider concept that nothing names has no page to lead to.
    let listed: BTreeSet<&str> = all.iter().map(|t| t.id).collect();
    for t in &mut all {
        t.wider.retain(|w| listed.contains(w));
    }
    all
}

/// The heading and the first paragraph of a note, without the headings that only number the text.
fn opening(note: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for block in note.split("\n\n").map(str::trim).filter(|b| !b.is_empty()) {
        let (heads, rest): (Vec<&str>, Vec<&str>) = block.lines().partition(|l| l.starts_with('#'));
        if out.is_empty() {
            out.extend(heads.first().map(|h| h.trim_start_matches('#').trim()));
        } else if heads.iter().any(|h| h.to_lowercase().contains("table of contents") || h.contains("References")) {
            break;
        }
        if !rest.is_empty() {
            out.push(block.trim_start_matches(heads.join("\n").as_str()).trim());
            break;
        }
    }
    out.join("\n\n")
}

fn authors(source: &str) -> String {
    let line = source.lines().take(12).find_map(|l| l.trim().strip_prefix("Authors:"));
    line.map(|l| l.trim().to_owned()).unwrap_or_default()
}

/// Names in a statement that belong to the library. A name is looked up from the namespace of `d` outwards, as Lean does.
fn mentions<'a>(d: &Decl, known: &BTreeSet<&'a str>) -> Vec<&'a str> {
    let word = |c: char| c.is_alphanumeric() || "._'!?\u{2080}\u{2081}\u{2082}\u{2083}\u{2084}".contains(c);
    let mut out: Vec<&str> = vec![];
    for token in d.signature.split(|c| !word(c)).map(|t| t.trim_matches('.')).filter(|t| t.chars().count() > 2) {
        let spaces = || d.name.match_indices('.').rev().map(|(i, _)| &d.name[..i]);
        let inside = |t: &str| spaces().find_map(|space| known.get(format!("{space}.{t}").as_str()));
        // `H.energyLevel` may be a field of the variable `H`, so its tail counts inside the namespace.
        let found = inside(token)
            .or_else(|| known.get(token))
            .or_else(|| token.split_once('.').filter(|(_, t)| t.chars().count() > 2).and_then(|(_, t)| inside(t)));
        if let Some(hit) = found.filter(|h| **h != d.name && !out.contains(*h)) {
            out.push(hit);
        }
    }
    out.truncate(12);
    out
}

/// Writes `library.json`, `topics.json` and one file for each area. `source` reads a file of a library.
pub fn write(
    dir: &Path,
    areas: &[Area],
    know: &Knowledge,
    source: impl Fn(&str, &str) -> Result<String>,
) -> Result<()> {
    let folder = dir.join("library");
    std::fs::create_dir_all(&folder)?;
    let listed: Vec<_> = areas
        .iter()
        .map(|a| Listed {
            repo: a.repo,
            id: &a.id,
            title: &a.title,
            modules: a
                .modules
                .iter()
                .map(|(module, e)| Names {
                    module,
                    names: e.decls.iter().map(|d| d.name.as_str()).collect(),
                    kinds: e.decls.iter().map(|d| if d.kind.is_proposition() { 't' } else { 'd' }).collect(),
                })
                .collect(),
        })
        .collect();
    std::fs::write(dir.join("library.json"), serde_json::to_string(&listed)?)?;
    let topics = topics(know);
    std::fs::write(dir.join("topics.json"), serde_json::to_string(&topics)?)?;
    let listed: BTreeSet<&str> = topics.iter().map(|t| t.id).collect();
    let known: BTreeSet<&str> = areas.iter().flat_map(Area::decls).map(|d| d.name.as_str()).collect();
    for a in areas {
        let mut full = BTreeMap::new();
        for (module, e) in &a.modules {
            let text = source(a.repo, &e.path)?;
            let notes = gp_lean::notes(&text);
            let decls = e.decls.iter().map(|decl| {
                let users = know.users(&decl.name);
                let about = know.concepts_of(&format!("decl:{}", decl.name));
                let about = about.iter().map(|c| c.id.trim_start_matches("concept:"));
                Read {
                    users: users.len(),
                    used_by: users.into_iter().take(8).collect(),
                    topics: about.filter(|t| listed.contains(t)).take(6).collect(),
                    decl,
                    // The first note is about the file, which is shown apart.
                    section: notes.iter().rposition(|n| n.line <= decl.line).filter(|k| *k > 0),
                    uses: mentions(decl, &known),
                }
            });
            let file = Full {
                path: &e.path,
                about: notes.first().map(|n| opening(&n.text)).unwrap_or_default(),
                authors: authors(&text),
                notes: notes.iter().map(|n| opening(&n.text)).collect(),
                decls: decls.collect(),
                source: text,
            };
            full.insert(module, file);
        }
        std::fs::write(folder.join(format!("{}.json", a.id)), serde_json::to_string(&full)?)?;
    }
    Ok(())
}

/// The words that go with `map.bin`.
#[derive(Serialize)]
struct MapWords<'a> {
    groups: &'a [gp_know::Group],
    modularity: f64,
    /// How each relation reads from its first end, and from its second.
    relations: Vec<(&'static str, &'static str)>,
    kinds: [&'static str; 4],
    /// `decl:` and the other ids, in the order of the map.
    ids: Vec<&'a str>,
    /// Names of the things whose id does not tell them, by their place in the map.
    titles: BTreeMap<u32, &'a str>,
    files: Vec<&'a str>,
    /// The file of each thing in `files`, and its line.
    at: Vec<(u32, u32)>,
}

/// Writes `map.json` and `map.bin`, the whole graph with a place for everything.
pub fn write_map(dir: &Path, know: &Knowledge) -> Result<()> {
    let map = know.map();
    let nodes = &know.graph().nodes;
    let files: BTreeSet<&str> = nodes.iter().map(|n| n.source.as_str()).collect();
    let files: Vec<&str> = files.into_iter().collect();
    let words = MapWords {
        groups: &map.groups,
        modularity: map.modularity,
        relations: Relation::ALL.iter().map(|(r, _)| r.words()).collect(),
        kinds: [Kind::Declaration, Kind::Doc, Kind::Scene, Kind::Concept].map(Kind::name),
        ids: nodes.iter().map(|n| n.id.as_str()).collect(),
        titles: nodes.iter().zip(0..).filter(|(n, _)| n.kind != Kind::Declaration).map(|(n, i)| (i, n.title.as_str())).collect(),
        at: nodes
            .iter()
            .map(|n| (files.binary_search(&n.source.as_str()).map_or(0, |i| i as u32), n.line.unwrap_or(0)))
            .collect(),
        files,
    };
    std::fs::write(dir.join("map.json"), serde_json::to_string(&words)?)?;
    std::fs::write(dir.join("map.bin"), map.atlas.to_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gp_lean::DeclKind;

    #[test]
    fn folders_become_readable_titles() {
        for (module, want) in [
            ("Physlib.Optics.Interface.Fresnel", "Optics"),
            ("PhyslibAlpha.ClassicalFieldTheory.KleinGordon.Basic", "Classical field theory"),
            ("PhyslibAlpha.LatticeQFT.OpenSquareLattice.Basic", "Lattice QFT"),
            ("Physlib.QFT.Wick", "QFT"),
            ("QuantumInfo.Entropy.VonNeumann", "Quantum information"),
            ("Physlib.Meta.Basic", "Tools for Lean"),
            ("Physlib", "Overview"),
        ] {
            assert_eq!(title(module), want, "{module}");
        }
    }

    #[test]
    fn notes_open_with_their_heading_and_first_paragraph() {
        let note = "# Fresnel\n\n## i. Overview\n\nLight at a surface.\nTwo lines.\n\n## ii. Key results\n\n- a";
        assert_eq!(opening(note), "Fresnel\n\nLight at a surface.\nTwo lines.");
        assert_eq!(opening("### A.1. Helpers"), "A.1. Helpers");
        assert_eq!(opening("## Title\nText"), "Title\n\nText");
        assert_eq!(opening("# T\n\n## iii. Table of contents\n\n- A"), "T");
    }

    #[test]
    fn mentioned_names_are_found_from_the_inside_out() {
        let d = Decl {
            name: "Optics.Snell.law".into(),
            kind: DeclKind::Theorem,
            signature: "(g : Geometry) : g.angle = Snell.index * other ∧ law".into(),
            doc: None,
            line: 1,
            end: 1,
            sorry: false,
            private: false,
            uses: vec![],
        };
        let known = BTreeSet::from([
            "Geometry",
            "Optics.Geometry",
            "Optics.Snell.index",
            "Optics.Snell.law",
            "index",
            "Optics.angle",
        ]);
        assert_eq!(mentions(&d, &known), ["Optics.Geometry", "Optics.angle", "Optics.Snell.index"]);
    }

    #[test]
    fn every_declaration_lands_in_exactly_one_area() {
        let decl = |name: &str, kind| Decl {
            name: name.into(),
            kind,
            signature: ": Prop".into(),
            doc: None,
            line: 1,
            end: 1,
            sorry: false,
            private: false,
            uses: vec![],
        };
        let entry = |names: &[&str]| ModuleEntry {
            path: "A.lean".into(),
            hash: String::new(),
            decls: names.iter().map(|n| decl(n, DeclKind::Theorem)).collect(),
        };
        let catalog = gp_sim::catalog();
        let cited = catalog[0].lean[0].name.as_str();
        let modules = [
            ("Physlib.Optics.A", entry(&["a", "b"])),
            ("PhyslibAlpha.Optics.B", entry(&[cited])),
            ("Physlib.Units.C", entry(&["c"])),
            ("Physlib.Units.Empty", entry(&[])),
        ];
        let index = Index {
            schema: String::new(),
            repo: "physlib".into(),
            commit: String::new(),
            modules: modules.into_iter().map(|(m, e)| (m.to_string(), e)).collect(),
        };
        let indexes = [index];
        let found = areas(&indexes, &catalog);
        assert_eq!(
            found.iter().map(|a| (a.id.as_str(), a.decls().count())).collect::<Vec<_>>(),
            [("optics", 3), ("units", 1)]
        );
        assert!(found[0].cited.contains(cited) && found[0].scenes.contains(catalog[0].id.as_str()));
        assert!(found[1].scenes.is_empty());
    }
}
