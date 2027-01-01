//! Which declaration uses which, read from source text.
//!
//! No toolchain is needed, so this works on a fresh clone. It sees what an author wrote, and misses what Lean fills in
//! by itself: instances, `simp` lemmas and coercions. `gp know links` compares it with the links of the compiled library.

use gp_lean::{Decl, code_only};
use std::collections::HashMap;

/// A link with the line of the mention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub target: u32,
    pub line: u32,
}

/// Looks names up the way Lean does, as far as text allows.
pub struct Names<'a> {
    full: HashMap<&'a str, u32>,
    /// Last parts that belong to one declaration only, for `x.foo` where the type of `x` is not written.
    last: HashMap<&'a str, Option<u32>>,
}

/// Mathlib and Lean have hundreds of these, so a match on the last part alone would be a guess.
const SHARED: &[&str] = &["symm", "trans", "congr", "refl", "ext", "apply", "toFun", "mono", "comp", "zero", "one"];

impl<'a> Names<'a> {
    pub fn new(all: impl Iterator<Item = (&'a str, u32)>) -> Self {
        let (mut full, mut last) = (HashMap::new(), HashMap::new());
        for (name, id) in all {
            full.entry(name).or_insert(id);
            if let Some((_, end)) = name.rsplit_once('.') {
                last.entry(end).and_modify(|e| *e = None).or_insert(Some(id));
            }
        }
        Self { full, last }
    }

    /// The declaration that `token` names inside `scope`, a list of prefixes from the innermost out.
    fn resolve(&self, token: &str, scope: &[String]) -> Option<u32> {
        let mut head = token.trim_start_matches("_root_.");
        loop {
            if !head.is_empty() && !token.starts_with('.') {
                let found = scope.iter().find_map(|s| self.full.get(format!("{s}.{head}").as_str()));
                if let Some(id) = found.or_else(|| self.full.get(head)) {
                    return Some(*id);
                }
            }
            // `S.energy.foo` may be a field of the declaration `S.energy`.
            match head.rsplit_once('.') {
                Some((h, _)) => head = h,
                None => break,
            }
        }
        // `h.momentum_const`: nothing says what `h` is, but only one declaration ends like this.
        let (_, end) = token.rsplit_once('.')?;
        if end.chars().count() < 4 || SHARED.contains(&end) {
            return None;
        }
        self.last.get(end).copied().flatten()
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?' | '.') || ('\u{2080}'..='\u{209c}').contains(&c)
}

/// The links of every declaration of one file, in the order of `decls`.
pub fn of_file(text: &str, decls: &[Decl], ids: &[u32], names: &Names) -> Vec<Vec<Use>> {
    let code = code_only(text);
    let lines: Vec<&str> = code.lines().collect();
    let opened: Vec<&str> = lines
        .iter()
        .filter_map(|l| l.trim_start().strip_prefix("open "))
        .flat_map(|l| l.split(" in").next().unwrap_or("").split_whitespace())
        .filter(|w| *w != "scoped" && w.chars().all(is_ident))
        .collect();
    decls
        .iter()
        .zip(ids)
        .map(|(d, &own)| {
            let mut scope = vec![];
            let mut prefix = d.name.as_str();
            while let Some((p, _)) = prefix.rsplit_once('.') {
                scope.push(p.to_owned());
                prefix = p;
            }
            let outer = scope.len();
            for o in &opened {
                scope.push((*o).to_owned());
                for k in 0..outer {
                    scope.push(format!("{}.{o}", scope[k]));
                }
            }
            let mut out: Vec<Use> = vec![];
            let first = d.line.saturating_sub(1) as usize;
            let last = (d.end.max(d.line) as usize).min(lines.len());
            for (n, line) in lines.iter().enumerate().take(last).skip(first) {
                for token in line.split(|c| !is_ident(c)) {
                    let token = token.trim_end_matches('.');
                    if token.chars().next().is_none_or(|c| c.is_numeric()) {
                        continue;
                    }
                    if let Some(target) = names.resolve(token, &scope)
                        && target != own
                        && !out.iter().any(|u| u.target == target)
                    {
                        out.push(Use { target, line: n as u32 + 1 });
                    }
                }
            }
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_resolve_in_their_namespace() {
        let src = "namespace P\n\ndef energy (x : Nat) : Nat := x\n\n/-- Not energy_const, a comment. -/\n\
                   lemma energy_const : energy 1 = 1 := rfl\n\nnamespace Q\nopen R\n\n\
                   lemma both (h : Nat) : energy h = h ∧ far = 1 :=\n  ⟨h.energy_const, rfl⟩\nend Q\nend P\n\n\
                   def R.far : Nat := 1\n";
        let decls = gp_lean::extract(src);
        let names = Names::new(decls.iter().zip(0..).map(|(d, i)| (d.name.as_str(), i)));
        let found = of_file(src, &decls, &[0, 1, 2, 3], &names);
        let at = |target, line| Use { target, line };
        assert_eq!(found, [vec![], vec![at(0, 6)], vec![at(0, 11), at(3, 11), at(1, 12)], vec![]]);
    }
}
