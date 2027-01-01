//! Registry of Lean repositories: add, clone, update and pin.
//!
//! The registry is a small JSON file meant to be committed. Checkouts are
//! plain git clones, and updates only ever fast-forward, so local work in a
//! checkout is never overwritten.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const REGISTRY_FILE: &str = "grandphysics.repos.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Repo {
    pub name: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The commit the scenes were last checked against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    pub repos: Vec<Repo>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub before: Option<String>,
    pub after: String,
}

impl Registry {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join(REGISTRY_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        let path = root.join(REGISTRY_FILE);
        std::fs::write(&path, serde_json::to_string_pretty(self)? + "\n")
            .with_context(|| format!("writing {}", path.display()))
    }

    pub fn get(&self, name: &str) -> Result<&Repo> {
        self.repos
            .iter()
            .find(|r| r.name == name)
            .with_context(|| format!("no repository named {name:?} in the registry"))
    }

    pub fn add(&mut self, url: &str, name: Option<&str>, branch: Option<&str>) -> Result<&Repo> {
        check_url(url)?;
        let name = match name {
            Some(n) => n.to_owned(),
            None => url
                .trim_end_matches('/')
                .trim_end_matches(".git")
                .rsplit(['/', ':'])
                .next()
                .unwrap_or("")
                .to_lowercase(),
        };
        ensure!(is_slug(&name), "repository name {name:?} must use letters, digits, '-', '_' or '.'");
        ensure!(branch.is_none_or(|b| !b.starts_with('-') && !b.is_empty()), "invalid branch name");
        ensure!(self.repos.iter().all(|r| r.name != name), "{name:?} is already registered");
        self.repos.push(Repo { name, url: url.into(), branch: branch.map(Into::into), commit: None });
        Ok(&self.repos[self.repos.len() - 1])
    }

    pub fn set_commit(&mut self, name: &str, commit: &str) {
        if let Some(r) = self.repos.iter_mut().find(|r| r.name == name) {
            r.commit = Some(commit.into());
        }
    }
}

fn is_slug(s: &str) -> bool {
    !s.is_empty() && !s.starts_with(['.', '-']) && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Only transports that cannot run local commands. Git's `ext::` helper and
/// option-like strings would otherwise turn a URL into code execution.
fn check_url(url: &str) -> Result<()> {
    let ok = ["https://", "ssh://", "git@"].iter().any(|p| url.starts_with(p));
    if !ok || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("{url:?} is not an https://, ssh:// or git@ repository address");
    }
    Ok(())
}

/// Finds a checkout inside `repos/`, or beside the project when the person
/// already keeps the repositories there.
pub fn locate(root: &Path, name: &str) -> Option<PathBuf> {
    let beside = root.parent().map(|p| p.join(name));
    [Some(root.join("repos").join(name)), beside].into_iter().flatten().find(|p| p.join(".git").exists())
}

fn git(dir: Option<&Path>, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("git");
    if let Some(d) = dir {
        cmd.arg("-C").arg(d);
    }
    let out = cmd.args(args).env("GIT_TERMINAL_PROMPT", "0").output().context("running git; is it installed?")?;
    ensure!(
        out.status.success(),
        "git {} failed: {}",
        args.first().unwrap_or(&""),
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

pub fn head(dir: &Path) -> Result<String> {
    git(Some(dir), &["rev-parse", "HEAD"])
}

fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Clones a repository, or fast-forwards an existing checkout.
pub fn sync(root: &Path, repo: &Repo) -> Result<(PathBuf, Update)> {
    check_url(&repo.url)?;
    ensure!(is_slug(&repo.name), "invalid repository name {:?}", repo.name);
    if let Some(dir) = locate(root, &repo.name) {
        let before = head(&dir)?;
        let dirty = git(Some(&dir), &["status", "--porcelain", "--untracked-files=no"])?;
        ensure!(dirty.is_empty(), "{} has local changes; commit or stash them before updating", dir.display());
        let target = repo.branch.as_deref().unwrap_or("HEAD");
        git(Some(&dir), &["fetch", "--quiet", "origin", target])?;
        git(Some(&dir), &["merge", "--quiet", "--ff-only", "FETCH_HEAD"])
            .with_context(|| format!("{} has commits of its own, so it cannot fast-forward", dir.display()))?;
        let after = head(&dir)?;
        return Ok((dir, Update { before: Some(before), after }));
    }
    let dir = root.join("repos").join(&repo.name);
    ensure!(!dir.exists(), "{} exists but is not a git checkout", dir.display());
    std::fs::create_dir_all(root.join("repos"))?;
    let target = dir.to_string_lossy();
    let mut args = vec!["clone", "--quiet", "--filter=blob:none"];
    if let Some(b) = &repo.branch {
        args.extend(["--branch", b]);
    }
    args.extend(["--", &repo.url, &target]);
    git(None, &args)?;
    // A first clone starts at the commit the scenes were checked against.
    if let Some(commit) = &repo.commit {
        ensure!(is_commit(commit), "invalid commit {commit:?} for {}", repo.name);
        git(Some(&dir), &["reset", "--quiet", "--hard", commit])?;
    }
    let after = head(&dir)?;
    Ok((dir, Update { before: None, after }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_rejects_dangerous_input() {
        let mut r = Registry::default();
        for url in ["ext::sh -c id", "--upload-pack=x", "file:///etc", "https://a b", "/tmp/x", ""] {
            assert!(r.add(url, None, None).is_err(), "{url}");
        }
        for name in ["..", "-x", "a/b", ""] {
            assert!(r.add("https://h/o/r", Some(name), None).is_err(), "{name}");
        }
        assert!(r.add("https://h/o/r", None, Some("--force")).is_err());
        assert_eq!(r.add("https://github.com/o/PhysLib.git", None, None).unwrap().name, "physlib");
        assert!(r.add("https://github.com/x/physlib", None, None).is_err());
    }

    fn run(dir: &Path, args: &[&str]) {
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        git(Some(dir), &[&id[..], args].concat()).unwrap();
    }

    #[test]
    fn update_fast_forwards_and_protects_local_changes() {
        let base = std::env::temp_dir().join(format!("gp-repos-{}", std::process::id()));
        let (up, root) = (base.join("up"), base.join("root"));
        std::fs::create_dir_all(&up).unwrap();
        std::fs::create_dir_all(root.join("repos")).unwrap();
        run(&up, &["init", "-q", "-b", "main"]);
        std::fs::write(up.join("A.lean"), "def a := 1\n").unwrap();
        run(&up, &["add", "."]);
        run(&up, &["commit", "-qm", "one"]);
        let dir = root.join("repos/lib");
        git(None, &["clone", "-q", up.to_str().unwrap(), dir.to_str().unwrap()]).unwrap();
        // The registry URL is only validated; the checkout's origin is used.
        let repo = Repo {
            name: "lib".into(),
            url: "https://example.com/lib".into(),
            branch: Some("main".into()),
            commit: None,
        };
        std::fs::write(up.join("A.lean"), "def a := 2\n").unwrap();
        run(&up, &["commit", "-qam", "two"]);

        let (_, u) = sync(&root, &repo).unwrap();
        assert!(u.before.as_ref().is_some_and(|b| *b != u.after));
        assert_eq!(u.after, head(&up).unwrap());

        std::fs::write(dir.join("A.lean"), "def mine := 3\n").unwrap();
        assert!(sync(&root, &repo).unwrap_err().to_string().contains("local changes"));
        assert_eq!(std::fs::read_to_string(dir.join("A.lean")).unwrap(), "def mine := 3\n");
        std::fs::remove_dir_all(&base).unwrap();
    }
}
