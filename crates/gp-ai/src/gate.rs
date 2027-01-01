use anyhow::{Context, Result, bail, ensure};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Commands that admit unproved statements or run code while Lean elaborates.
const FORBIDDEN: &[&str] = &[
    "sorry",
    "admit",
    "axiom",
    "unsafe",
    "opaque",
    "extern",
    "implemented_by",
    "export_name",
    "csimp",
    "native_decide",
    "bv_decide",
    "#eval",
    "#eval!",
    "#exec",
    "#reduce",
    "#print",
    "run_cmd",
    "run_tac",
    "run_meta",
    "run_elab",
    "by_elab",
    "elab",
    "elab_rules",
    "macro",
    "macro_rules",
    "syntax",
    "declare_syntax_cat",
    "notation",
    "infix",
    "infixl",
    "infixr",
    "prefix",
    "postfix",
    "simproc",
    "dsimproc",
    "initialize",
    "builtin_initialize",
    "set_option",
    "attribute",
    "include_str",
];

const AXIOMS: &[&str] = &["propext", "Classical.choice", "Quot.sound"];

/// Refuses drafts that could fake a proof or execute code.
///
/// This is a filter in front of the kernel check, not a sandbox: a draft still
/// runs Lean's elaborator with the permissions of the calling user.
pub fn screen(src: &str, allowed_imports: &[String]) -> Result<()> {
    let code = gp_lean::code_only(src);
    for line in code.lines() {
        let mut words = line.split_whitespace().skip_while(|w| matches!(*w, "public" | "meta"));
        if words.next() == Some("import") {
            let module = words.find(|w| *w != "all").unwrap_or("");
            ensure!(
                allowed_imports
                    .iter()
                    .any(|a| module == a || module.strip_prefix(a.as_str()).is_some_and(|r| r.starts_with('.'))),
                "import of {module:?} is not allowed here"
            );
        }
    }
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '#' | '!' | '\'');
    for token in code.split(|c: char| !word(c)) {
        if FORBIDDEN.contains(&token) {
            bail!("{token:?} is not allowed in generated Lean");
        }
    }
    Ok(())
}

/// Runs the Lean kernel on a draft.
pub struct LeanGate {
    /// For example `["lean"]`, or `["lake", "env", "lean"]` inside a project.
    pub command: Vec<String>,
    pub dir: Option<PathBuf>,
    pub allowed_imports: Vec<String>,
    pub timeout: Duration,
}

impl LeanGate {
    /// Returns the names of the theorems the kernel accepted.
    pub fn check(&self, src: &str) -> Result<Vec<String>> {
        screen(src, &self.allowed_imports)?;
        let theorems: Vec<String> = gp_lean::extract(src)
            .into_iter()
            .filter(|d| d.kind.is_proposition() && !d.private)
            .map(|d| d.name)
            .collect();
        ensure!(!theorems.is_empty(), "the file states no theorem, so there is nothing to check");

        let audit: String = theorems.iter().map(|t| format!("\n#print axioms {t}")).collect();
        let report = self.run(&format!("{src}\n{audit}\n"))?;
        for t in &theorems {
            let clean = report.lines().any(|l| l.contains(&format!("'{t}' does not depend on any axioms")))
                || axioms_of(&report, t).is_some_and(|used| used.iter().all(|a| AXIOMS.contains(&a.as_str())));
            ensure!(clean, "the axioms behind {t} could not be confirmed:\n{report}");
        }
        Ok(theorems)
    }

    fn run(&self, src: &str) -> Result<String> {
        let (program, args) = self.command.split_first().context("no Lean command configured")?;
        let scratch = std::env::temp_dir().join(format!("gp-gate-{}-{}", std::process::id(), serial()));
        std::fs::create_dir(&scratch)?;
        let file = scratch.join("Draft.lean");
        let (out, log) = (scratch.join("out"), scratch.join("err"));
        let result = (|| {
            std::fs::write(&file, src)?;
            let mut cmd = Command::new(program);
            cmd.args(args).arg(&file).stdin(Stdio::null());
            cmd.stdout(std::fs::File::create(&out)?).stderr(std::fs::File::create(&log)?);
            if let Some(dir) = &self.dir {
                cmd.current_dir(dir);
            }
            let mut child = cmd.spawn().with_context(|| format!("starting {program:?}; is Lean installed?"))?;
            let start = Instant::now();
            let status = loop {
                if let Some(status) = child.try_wait()? {
                    break status;
                }
                if start.elapsed() > self.timeout {
                    child.kill().ok();
                    child.wait().ok();
                    bail!("Lean did not finish within {} s", self.timeout.as_secs());
                }
                std::thread::sleep(Duration::from_millis(20));
            };
            let text = std::fs::read_to_string(&out)? + &std::fs::read_to_string(&log)?;
            let text = text.replace(&*file.to_string_lossy(), "Draft.lean");
            ensure!(status.success(), "Lean rejected the file:\n{}", text.chars().take(6000).collect::<String>());
            Ok(text)
        })();
        std::fs::remove_dir_all(&scratch).ok();
        result
    }
}

/// Lean wraps long axiom lists, so the bracketed list is read across lines.
fn axioms_of(report: &str, theorem: &str) -> Option<Vec<String>> {
    let tail = report.split_once(&format!("'{theorem}' depends on axioms: ["))?.1;
    Some(tail.split_once(']')?.0.split(',').map(|a| a.trim().to_owned()).collect())
}

fn serial() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screening() {
        let allow = ["Physlib".to_string()];
        for ok in
            ["import Physlib.Units\ntheorem a : 1 = 1 := rfl", "-- sorry, axiom\ntheorem sorry_free : True := trivial"]
        {
            screen(ok, &allow).unwrap();
        }
        for bad in [
            "theorem a : False := sorry",
            "axiom a : False",
            "#eval IO.println 1",
            "import Lean\n",
            "import PhyslibEvil",
            "@[implemented_by f] def g := 1",
            "theorem a : False := by native_decide",
            "run_cmd pure ()",
            "set_option debug.skipKernelTC true",
        ] {
            assert!(screen(bad, &allow).is_err(), "{bad}");
        }
    }

    /// Runs when `GP_LEAN` names a Lean binary, as it does in CI.
    #[test]
    fn kernel() {
        let Ok(lean) = std::env::var("GP_LEAN") else {
            eprintln!("GP_LEAN is not set, kernel gate not exercised");
            return;
        };
        let gate = |secs| LeanGate {
            command: vec![lean.clone()],
            dir: None,
            allowed_imports: vec![],
            timeout: Duration::from_secs(secs),
        };
        let good =
            "theorem double (n : Nat) : n + n = 2 * n := by omega\ntheorem em' (p : Prop) : p ∨ ¬p := Classical.em p";
        assert_eq!(gate(60).check(good).unwrap(), ["double", "em'"]);
        let e = gate(60).check("theorem wrong (n : Nat) : n + 1 = n := by omega").unwrap_err().to_string();
        assert!(e.contains("Draft.lean"), "{e}");
        assert!(gate(60).check("def x := 1").unwrap_err().to_string().contains("no theorem"));
    }
}
