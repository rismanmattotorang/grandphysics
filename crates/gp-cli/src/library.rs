//! Every declaration of every cloned library, sorted by area of physics, for reading in the player.

use anyhow::Result;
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

/// Statements of one area, read when someone opens it.
#[derive(Serialize)]
struct Full<'a> {
    path: &'a str,
    decls: &'a [Decl],
}

/// Writes `library.json` and one file for each area.
pub fn write(dir: &Path, areas: &[Area]) -> Result<()> {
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
    for a in areas {
        let full: BTreeMap<_, _> =
            a.modules.iter().map(|(m, e)| (m, Full { path: &e.path, decls: &e.decls })).collect();
        std::fs::write(folder.join(format!("{}.json", a.id)), serde_json::to_string(&full)?)?;
    }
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
    fn every_declaration_lands_in_exactly_one_area() {
        let decl = |name: &str, kind| Decl {
            name: name.into(),
            kind,
            signature: ": Prop".into(),
            doc: None,
            line: 1,
            sorry: false,
            private: false,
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
