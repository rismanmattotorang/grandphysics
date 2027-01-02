//! Which declaration uses which, read from source text.
//!
//! No toolchain is needed, so this works on a fresh clone. It sees what an author wrote, and misses what Lean fills in
//! by itself: instances, `simp` lemmas and coercions. `gp know links` compares it with the links of the compiled library.

use gp_lean::{Decl, code_only};
use std::collections::{HashMap, HashSet};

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
    /// With the namespace of the declaration, which is the type that has the field.
    last: HashMap<&'a str, Option<(&'a str, u32)>>,
}

/// Mathlib and Lean have hundreds of these, so a match on the last part alone would be a guess.
const SHARED: &[&str] = &["symm", "trans", "congr", "refl", "ext", "apply", "toFun", "mono", "comp", "zero", "one"];

/// Tactics whose names a library also gives to declarations, such as `Space.ring`.
const TACTICS: &[&str] = &[
    "abel",
    "apply",
    "cases",
    "constructor",
    "exact",
    "ext",
    "field_simp",
    "gcongr",
    "grind",
    "group",
    "induction",
    "linarith",
    "module",
    "nlinarith",
    "norm_num",
    "omega",
    "positivity",
    "rfl",
    "ring",
    "ring_nf",
    "simp",
    "split",
    "symm",
    "trans",
    "use",
];

impl<'a> Names<'a> {
    pub fn new(all: impl Iterator<Item = (&'a str, u32)>) -> Self {
        let (mut full, mut last) = (HashMap::new(), HashMap::new());
        for (name, id) in all {
            full.entry(name).or_insert(id);
            if let Some((space, end)) = name.rsplit_once('.') {
                let kind = space.rsplit('.').next().unwrap_or(space);
                last.entry(end).and_modify(|e| *e = None).or_insert(Some((kind, id)));
            }
        }
        Self { full, last }
    }

    /// The declaration that `token` names inside `scope`, a list of prefixes from the innermost out.
    /// `local` says that its first part is an argument or a variable, so only a field of it can be meant.
    /// `words` are all names of the file.
    fn resolve(&self, token: &str, scope: &[String], local: bool, words: &HashSet<&str>) -> Option<u32> {
        // `a` or `ε` on its own is almost always a variable, and text alone cannot tell.
        let local = local || token.chars().count() == 1 || TACTICS.contains(&token);
        let mut head = token.trim_start_matches("_root_.");
        loop {
            if !local && !head.is_empty() && !token.starts_with('.') {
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
        // `h.momentum_const`: nothing says what `h` is, but only one declaration ends like this. Mathlib may have one
        // too, so the type with this field must stand somewhere in the same file.
        let (_, end) = token.rsplit_once('.')?;
        if end.chars().count() < 4 || SHARED.contains(&end) {
            return None;
        }
        self.last.get(end).copied().flatten().filter(|(kind, _)| words.contains(kind)).map(|(_, id)| id)
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?' | '.') || ('\u{2080}'..='\u{209c}').contains(&c)
}

/// Words that bring new names, up to the next `,`, `:`, `=>`, `↦`, `:=`, `∈` or `←`.
const BINDERS: &[&str] =
    &["fun", "let", "have", "intro", "intros", "rintro", "obtain", "rcases", "set", "haveI", "letI"];
const SIGNS: &[char] = &['λ', '∀', '∃', '∑', '∏', '∫', '⨆', '⨅', '⋃', '⋂'];

/// Names that the text itself brings: arguments, and what `fun`, `∀`, `let` or `intro` bind. A declaration called `a`
/// is not meant where `a` is an argument. `arguments` says whether the text is a list of arguments from its start.
fn bound<'t>(text: &'t str, arguments: bool, out: &mut HashSet<&'t str>) {
    // A name counts only when something says that it is new: `:` after a bracket, or a binding word before it.
    let mut pending: Vec<&str> = vec![];
    let mut bracket: Vec<(usize, bool)> = vec![];
    let mut binding = false;
    let mut signature = arguments;
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if is_ident(c) && c != '.' {
            let mut end = i + c.len_utf8();
            while let Some(&(j, d)) = it.peek().filter(|(_, d)| is_ident(*d)) {
                end = j + d.len_utf8();
                it.next();
            }
            let word = &text[i..end];
            if BINDERS.contains(&word) {
                binding = true;
                pending.clear();
            } else if !word.contains('.') {
                pending.push(word);
            }
            continue;
        }
        let next = it.peek().map(|n| n.1);
        match c {
            c if SIGNS.contains(&c) => {
                binding = true;
                pending.clear();
            }
            '(' | '{' | '[' | '⦃' => {
                if binding {
                    out.extend(pending.drain(..));
                }
                bracket.push((pending.len(), binding || signature && bracket.is_empty()));
            }
            ')' | '}' | ']' | '⦄' => {
                if let Some((from, _)) = bracket.pop() {
                    pending.truncate(from);
                }
            }
            ':' if next == Some('=') => {
                if binding {
                    out.extend(pending.drain(..));
                }
                (binding, signature) = (false, false);
                pending.clear();
            }
            ':' => {
                let (from, new) = bracket.last().copied().unwrap_or((0, binding));
                if new {
                    out.extend(pending.drain(from.min(pending.len())..));
                }
                pending.truncate(from);
                // The result of a declaration starts here, and no more arguments follow.
                if bracket.is_empty() {
                    signature = false;
                }
                binding &= !bracket.is_empty();
            }
            ',' | '↦' | '∈' | '←' | '=' | '⟩' | '|' => {
                if binding {
                    out.extend(pending.drain(..));
                    // `⟨x, y⟩` and `∫ x, ∫ y` go on or begin anew. Only the arrow and the comma after a sign end it.
                    binding =
                        c == '⟩' || c == ',' && text[i..].contains('⟩') && text[..i].rfind('⟨') > text[..i].rfind('⟩');
                }
                pending.clear();
            }
            '⟨' | '_' | ' ' | '\n' | '\t' => {}
            _ => {
                if !binding {
                    pending.clear();
                }
            }
        }
    }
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
    let words: HashSet<&str> = code.split(|c| !is_ident(c)).flat_map(|w| w.split('.')).collect();
    // `variable` gives its names to everything below it.
    let starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].trim_start().starts_with("variable")).collect();
    let mut shared: Vec<(usize, HashSet<&str>)> = vec![];
    for i in starts {
        let more = lines[i + 1..].iter().take_while(|l| l.starts_with(' ') && !l.trim().is_empty());
        let mut names = HashSet::new();
        for line in [&lines[i].trim_start()["variable".len()..]].into_iter().chain(more.copied()) {
            bound(line, true, &mut names);
        }
        shared.push((i, names));
    }
    // Where each line begins, to cut a declaration out of the text.
    let begin: Vec<usize> =
        lines.iter().map(|l| l.as_ptr() as usize - code.as_ptr() as usize).chain([code.len()]).collect();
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
            let mut local = HashSet::new();
            if first < last {
                bound(&code[begin[first]..begin[last]], true, &mut local);
            }
            let is_local = |w: &str| {
                let head = w.split('.').next().unwrap_or(w);
                local.contains(head) || shared.iter().take_while(|s| s.0 < first).any(|s| s.1.contains(head))
            };
            for (n, line) in lines.iter().enumerate().take(last).skip(first) {
                for token in line.split(|c| !is_ident(c)) {
                    let token = token.trim_end_matches('.');
                    if token.chars().next().is_none_or(|c| c.is_numeric()) {
                        continue;
                    }
                    if let Some(target) = names.resolve(token, &scope, is_local(token), &words)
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

    #[test]
    fn an_argument_hides_a_declaration_with_its_name() {
        let src = "def aa : Nat := 1\n\ndef bb : Nat := 2\n\nlemma one (aa : Nat) : aa = bb := rfl\n\n\
                   lemma two : aa = bb := by\n  have h : ∀ bb, bb = bb := fun bb => rfl\n  exact h\n\n\
                   variable {aa : Nat}\n\nlemma three : (aa : Nat) = bb := rfl\n";
        let decls = gp_lean::extract(src);
        let names = Names::new(decls.iter().zip(0..).map(|(d, i)| (d.name.as_str(), i)));
        let found = of_file(src, &decls, &[0, 1, 2, 3, 4], &names);
        let targets: Vec<Vec<u32>> = found.iter().map(|u| u.iter().map(|u| u.target).collect()).collect();
        assert_eq!(targets, [vec![], vec![], vec![1], vec![0], vec![1]]);
    }

    #[test]
    fn bound_names_are_read_from_binders() {
        let names = |text| {
            let mut out = HashSet::new();
            bound(text, true, &mut out);
            let mut out: Vec<&str> = out.into_iter().collect();
            out.sort_unstable();
            out
        };
        assert_eq!(names("lemma x (m k : ℝ) {n : ℕ} [Fact p] (h : m = c) : E m = q"), ["h", "k", "m", "n"]);
        assert_eq!(names("def f : ℝ → ℝ := fun x y => g x"), ["x", "y"]);
        assert_eq!(
            names(": ∀ t (s : S), ∃ u, r t u := by\n  intro t s\n  obtain ⟨v, w⟩ := z t"),
            ["s", "t", "u", "v", "w"]
        );
        assert_eq!(names(": x = y := foo (bar : ℝ)"), [] as [&str; 0], "a type after a term binds nothing");
    }
}
