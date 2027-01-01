use gp_lean::{Decl, Index, ModuleEntry};
use std::path::{Path, PathBuf};

/// The Lean sources that the open project can show.
#[derive(Default)]
pub struct Library {
    repos: Vec<(PathBuf, Index)>,
}

impl Library {
    /// Looks for a GrandPhysics registry in or just above the open folders, and
    /// treats an open folder with a Lake file as a repository of its own.
    pub fn load(folders: &[PathBuf]) -> Self {
        let mut dirs: Vec<(String, PathBuf)> = Vec::new();
        for folder in folders {
            for root in std::iter::once(folder.as_path()).chain(folder.parent()) {
                if !root.join(gp_repos::REGISTRY_FILE).exists() {
                    continue;
                }
                match gp_repos::Registry::load(root) {
                    Ok(registry) => {
                        for repo in registry.repos {
                            if let Some(dir) = gp_repos::locate(root, &repo.name) {
                                dirs.push((repo.name, dir));
                            }
                        }
                    }
                    Err(error) => eprintln!("{error:#}"),
                }
            }
            if ["lakefile.toml", "lakefile.lean"].iter().any(|f| folder.join(f).exists()) {
                let name = folder.file_name().map_or("project".into(), |n| n.to_string_lossy().into_owned());
                dirs.push((name, folder.clone()));
            }
        }
        let mut library = Self::default();
        for (name, dir) in dirs {
            let dir = dir.canonicalize().unwrap_or(dir);
            if library.repos.iter().any(|(d, _)| *d == dir) {
                continue;
            }
            let commit = gp_repos::head(&dir).unwrap_or_default();
            match gp_lean::index_tree(&dir, &name, &commit, None) {
                Ok((index, _)) => library.repos.push((dir, index)),
                Err(error) => eprintln!("indexing {}: {error:#}", dir.display()),
            }
        }
        library
    }

    pub fn repos(&self) -> impl Iterator<Item = (&Path, &Index)> {
        self.repos.iter().map(|(dir, ix)| (dir.as_path(), ix))
    }

    pub fn is_empty(&self) -> bool {
        self.repos.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<(&Path, &ModuleEntry, &Decl)> {
        self.repos.iter().find_map(|(dir, ix)| ix.find(name).map(|(_, e, d)| (dir.as_path(), e, d)))
    }

    /// The scene that cites the most declarations of a source file.
    pub fn scene_for(&self, file: &Path) -> Option<String> {
        let file = file.canonicalize().ok()?;
        let score = |spec: &gp_scene::SceneSpec| {
            spec.lean.iter().filter(|l| self.find(&l.name).is_some_and(|(dir, e, _)| dir.join(&e.path) == file)).count()
        };
        let (best, spec) = gp_sim::catalog().into_iter().map(|s| (score(&s), s)).max_by_key(|(n, _)| *n)?;
        (best > 0).then_some(spec.id)
    }
}
