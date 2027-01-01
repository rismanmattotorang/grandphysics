//! What the cited declarations said when the scenes were written from them.
//!
//! A name can stay while its meaning changes. So `cited.json` keeps the text each scene was compared with:
//! the whole source of a definition, because the scene computes with its body, and the statement of a theorem,
//! because its proof does not matter here. `gp check` fails when the library says something else, until a person
//! has reread the scene and run `gp check --accept`.

use anyhow::{Context, Result};
use gp_lean::{Decl, DeclKind};
use gp_scene::Role;
use std::collections::BTreeMap;
use std::path::Path;

pub type Cited = BTreeMap<String, String>;

const FILE: &str = "crates/gp-cli/src/cited.json";

pub fn accepted() -> Result<Cited> {
    serde_json::from_str(include_str!("cited.json")).context("cited.json")
}

pub fn accept(root: &Path, now: &Cited) -> Result<()> {
    let file = root.join(FILE);
    std::fs::write(&file, serde_json::to_string_pretty(now)? + "\n")
        .with_context(|| format!("writing {}. Run this in the GrandPhysics repository", file.display()))
}

/// A theorem can be checked and not drawn, and a definition the other way around.
pub fn fits(role: Role, kind: DeclKind) -> bool {
    kind.is_proposition() == (role == Role::Checks)
}

/// The text a scene rests on, without comments and without the breaks between words.
pub fn text(role: Role, d: &Decl, file: &str) -> String {
    let said = match role {
        Role::Checks => d.signature.clone(),
        Role::Defines => {
            let (from, to) = (d.line.saturating_sub(1) as usize, d.end.max(d.line) as usize);
            gp_lean::code_only(file).lines().take(to).skip(from).collect::<Vec<_>>().join(" ")
        }
    };
    format!("{:?} {}", d.kind, said.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "/-- Energy. -/\nnoncomputable def energy (m v : ℝ) : ℝ :=\n  1 / 2 * m * v ^ 2\n\ntheorem energy_nonneg (h : 0 ≤ m) : 0 ≤ energy m v := by\n  positivity\n";

    fn said(file: &str, name: &str, role: Role) -> String {
        let decls = gp_lean::extract(file);
        text(role, decls.iter().find(|d| d.name == name).unwrap(), file)
    }

    #[test]
    fn a_new_body_counts_for_a_definition_and_a_new_proof_does_not_count_for_a_theorem() {
        let (def, thm) = (said(FILE, "energy", Role::Defines), said(FILE, "energy_nonneg", Role::Checks));
        assert!(def.contains("1 / 2 * m * v ^ 2"), "{def}");
        let halved = FILE.replace("1 / 2 * m", "m");
        assert_ne!(said(&halved, "energy", Role::Defines), def);
        assert_eq!(said(&halved, "energy_nonneg", Role::Checks), thm);
        let proved = FILE.replace("positivity", "unfold energy\n  positivity");
        assert_eq!(said(&proved, "energy_nonneg", Role::Checks), thm);
        let weaker = FILE.replace("0 ≤ energy", "-1 ≤ energy");
        assert_ne!(said(&weaker, "energy_nonneg", Role::Checks), thm);
        // New line breaks say nothing new.
        assert_eq!(said(&FILE.replace(":=\n ", ":="), "energy", Role::Defines), def);
    }

    #[test]
    fn every_citation_of_a_built_in_scene_has_an_accepted_text() {
        let accepted = accepted().unwrap();
        let cited: std::collections::BTreeSet<_> =
            gp_sim::catalog().into_iter().flat_map(|s| s.lean).map(|l| l.name).collect();
        assert!(cited.iter().eq(accepted.keys()), "run `gp check --accept`");
    }
}
