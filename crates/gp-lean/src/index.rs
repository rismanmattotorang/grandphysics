use crate::{Decl, INDEX_SCHEMA, extract};
use anyhow::{Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModuleEntry {
    /// SHA-256 of the file, the key for incremental re-indexing.
    pub hash: String,
    pub path: String,
    pub decls: Vec<Decl>,
}

/// Declarations of a whole checkout, keyed by module name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Index {
    pub schema: String,
    pub repo: String,
    pub commit: String,
    pub modules: BTreeMap<String, ModuleEntry>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct IndexStats {
    pub modules: usize,
    pub declarations: usize,
    pub propositions: usize,
    pub documented: usize,
    pub with_sorry: usize,
}

impl Index {
    pub fn stats(&self) -> IndexStats {
        let mut s = IndexStats { modules: self.modules.len(), ..Default::default() };
        for d in self.modules.values().flat_map(|m| &m.decls) {
            s.declarations += 1;
            s.propositions += usize::from(d.kind.is_proposition());
            s.documented += usize::from(d.doc.is_some());
            s.with_sorry += usize::from(d.sorry);
        }
        s
    }

    pub fn find(&self, name: &str) -> Option<(&str, &ModuleEntry, &Decl)> {
        self.modules.iter().find_map(|(module, e)| Some((module.as_str(), e, e.decls.iter().find(|d| d.name == name)?)))
    }

    /// Case-insensitive search over names and docstrings; names rank first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<(&str, &Decl)> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut hits: Vec<(usize, &str, &Decl)> = self
            .modules
            .iter()
            .flat_map(|(m, e)| e.decls.iter().map(move |d| (m.as_str(), d)))
            .filter_map(|(m, d)| {
                let name = d.name.to_lowercase();
                let doc = d.doc.as_deref().unwrap_or("").to_lowercase();
                words.iter().all(|w| name.contains(w) || doc.contains(w)).then(|| {
                    let misses = words.iter().filter(|w| !name.contains(w.as_str())).count();
                    (misses * 1000 + d.name.len(), m, d)
                })
            })
            .collect();
        hits.sort_by_key(|h| h.0);
        hits.into_iter().take(limit).map(|(_, m, d)| (m, d)).collect()
    }
}

/// What an upstream update changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct IndexDelta {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// Same name, different statement: scenes bound to these need review.
    pub changed: Vec<String>,
}

pub fn diff(old: &Index, new: &Index) -> IndexDelta {
    let table = |ix: &Index| -> BTreeMap<String, String> {
        ix.modules.values().flat_map(|m| &m.decls).map(|d| (d.name.clone(), d.signature.clone())).collect()
    };
    let (a, b) = (table(old), table(new));
    IndexDelta {
        added: b.keys().filter(|k| !a.contains_key(*k)).cloned().collect(),
        removed: a.keys().filter(|k| !b.contains_key(*k)).cloned().collect(),
        changed: a.iter().filter(|(k, v)| b.get(*k).is_some_and(|w| w != *v)).map(|(k, _)| k.clone()).collect(),
    }
}

/// Indexes every `.lean` file under `root`, reusing entries of `previous`
/// whose content hash is unchanged. Returns the index and the reuse count.
pub fn index_tree(root: &Path, repo: &str, commit: &str, previous: Option<&Index>) -> Result<(Index, usize)> {
    let mut files = Vec::new();
    walk(root, &mut files)?;
    let entries = files
        .par_iter()
        .map(|file| -> Result<(String, ModuleEntry, bool)> {
            let bytes = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
            let hash = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
            let rel = file.strip_prefix(root).unwrap_or(file);
            let path = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            let module = path.trim_end_matches(".lean").replace('/', ".");
            if let Some(old) = previous.and_then(|p| p.modules.get(&module)).filter(|m| m.hash == hash) {
                return Ok((module, old.clone(), true));
            }
            let decls = extract(&String::from_utf8_lossy(&bytes));
            Ok((module, ModuleEntry { hash, path, decls }, false))
        })
        .collect::<Result<Vec<_>>>()?;
    let reused = entries.iter().filter(|e| e.2).count();
    let modules = entries.into_iter().map(|(m, e, _)| (m, e)).collect();
    Ok((Index { schema: INDEX_SCHEMA.into(), repo: repo.into(), commit: commit.into(), modules }, reused))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("listing {}", dir.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        let kind = entry.file_type()?;
        // Skips `.lake`, `.git` and similar; links are not followed.
        if kind.is_dir() && !name.to_string_lossy().starts_with('.') {
            walk(&entry.path(), out)?;
        } else if kind.is_file() && entry.path().extension().is_some_and(|e| e == "lean") {
            out.push(entry.path());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_unchanged_files_and_reports_changes() {
        let dir = std::env::temp_dir().join(format!("gp-lean-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("P")).unwrap();
        std::fs::write(dir.join("P/A.lean"), "def a : Nat := 1\n").unwrap();
        std::fs::write(dir.join("P/B.lean"), "def b : Nat := 1\ndef c : Nat := 1\n").unwrap();
        let (one, reused) = index_tree(&dir, "r", "1", None).unwrap();
        assert_eq!((reused, one.stats().declarations), (0, 3));
        std::fs::write(dir.join("P/B.lean"), "def b : Int := 1\ndef d : Nat := 1\n").unwrap();
        let (two, reused) = index_tree(&dir, "r", "2", Some(&one)).unwrap();
        let (fresh, _) = index_tree(&dir, "r", "2", None).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(reused, 1);
        assert_eq!(two, fresh);
        let d = diff(&one, &two);
        assert_eq!((d.added, d.removed, d.changed), (vec!["d".into()], vec!["c".into()], vec!["b".into()]));
    }
}
