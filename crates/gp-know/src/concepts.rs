//! Physics concepts, from the Physics Subject Headings of the American Physical Society (CC0 1.0).
//!
//! The names, their other names and their order from broad to narrow were written by physicists, so the graph does not
//! rest on a list of our own. A concept is linked to a text only where the text contains one of its names.

use crate::terms::{plain, words};
use std::collections::HashMap;

pub struct Concept {
    /// The last part of the DOI `10.29172/…`.
    pub doi: &'static str,
    pub label: &'static str,
    pub other: Vec<&'static str>,
    pub broader: Vec<u32>,
    pub related: Vec<u32>,
}

/// One-word names that mean something else in mathematics or in a library of code, in the singular.
const OTHER_MEANING: &str = "cell cluster composition cycle device diamond domain fiber fibre folding growth heart interface junction leaf \
    leave localization material memory nesting paint path promoter regeneration star surface synthesis target \
    telescope touch translation unfolding";

static TABLE: &str = include_str!("../data/physh.tsv");

pub fn all() -> Vec<Concept> {
    let rows: Vec<Vec<&str>> = TABLE.lines().map(|l| l.split('\t').collect()).collect();
    let at: HashMap<&str, u32> = rows.iter().zip(0..).map(|(r, i)| (r[0], i)).collect();
    let list = |s: &'static str| s.split('|').filter(|x| !x.is_empty()).collect::<Vec<_>>();
    rows.iter()
        .map(|r| Concept {
            doi: r[0],
            label: r[1],
            other: list(r[2]),
            broader: list(r[3]).iter().map(|d| at[d]).collect(),
            related: list(r[4]).iter().map(|d| at[d]).collect(),
        })
        .collect()
}

/// A concept named in a text, with the bytes that name it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mention {
    pub concept: u32,
    pub start: usize,
    pub end: usize,
}

/// The words of a name in the singular. Stems would find `Betweenness` in every `between`, and `Integral equations`
/// wherever somebody integrates an equation.
struct Name {
    words: Vec<String>,
    /// A short name that leaves `quantum` out, as `harmonic oscillator`, is the concept only where the text says it.
    quantum: bool,
    concept: u32,
}

/// Finds the names of concepts in text, longest first.
pub struct Finder {
    by_first: HashMap<String, Vec<Name>>,
}

fn singular(word: &str) -> String {
    let w: String = word.to_lowercase().chars().map(plain).collect();
    let w = w.strip_suffix("'s").unwrap_or(&w);
    match w.strip_suffix("ies") {
        Some(w) => format!("{w}y"),
        None if ["ss", "us", "is"].iter().any(|end| w.ends_with(end)) => w.to_owned(),
        None => w.strip_suffix('s').unwrap_or(w).to_owned(),
    }
}

impl Finder {
    pub fn new(concepts: &[Concept]) -> Self {
        let mut by_first: HashMap<String, Vec<Name>> = HashMap::new();
        for (c, concept) in concepts.iter().zip(0..) {
            for name in std::iter::once(&c.label).chain(&c.other) {
                let says = |n: &str| n.to_lowercase().contains("quantum");
                let quantum = says(c.label) && !says(name) && c.label.to_lowercase().contains(&name.to_lowercase());
                let words: Vec<String> = words(name).iter().map(|(_, w)| singular(w)).collect();
                let unclear = match &words[..] {
                    // Short names such as `SANS` or `TEM` are everyday words or code when case is lost.
                    [one] => one.chars().count() < 4 || OTHER_MEANING.split(' ').any(|w| w == one),
                    // `A = 5` names a nucleus there and a value here.
                    all => all.iter().any(|w| w.chars().count() == 1 && w.chars().all(char::is_alphabetic)),
                };
                if let (Some(first), false) = (words.first(), unclear) {
                    by_first.entry(first.clone()).or_default().push(Name { words, quantum, concept });
                }
            }
        }
        by_first.values_mut().for_each(|v| v.sort_by_key(|n| (std::cmp::Reverse(n.words.len()), n.concept)));
        Self { by_first }
    }

    pub fn find(&self, text: &str) -> Vec<Mention> {
        let found: Vec<(usize, usize, String)> =
            words(text).into_iter().map(|(at, w)| (at, at + w.len(), singular(w))).collect();
        let quantum = found.iter().any(|f| f.2 == "quantum");
        let mut out: Vec<Mention> = vec![];
        let mut i = 0;
        while i < found.len() {
            let fits = |n: &&Name| {
                (quantum || !n.quantum)
                    && i + n.words.len() <= found.len()
                    && n.words.iter().zip(&found[i..]).all(|(a, b)| *a == b.2)
            };
            let hit = self.by_first.get(&found[i].2).and_then(|v| v.iter().find(fits));
            let Some(Name { words, concept, .. }) = hit else {
                i += 1;
                continue;
            };
            let m = Mention { concept: *concept, start: found[i].0, end: found[i + words.len() - 1].1 };
            if !out.iter().any(|o| o.concept == m.concept) {
                out.push(m);
            }
            i += words.len();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_concept_is_found_by_any_of_its_names() {
        let all = all();
        let f = Finder::new(&all);
        let text = "In FLRW models a harmonicOscillator meets Kerr microscopy and tests of Bell inequalities.";
        let names: Vec<_> =
            f.find(text).iter().map(|m| (all[m.concept as usize].label, &text[m.start..m.end])).collect();
        assert!(names.contains(&("Kerr effect", "Kerr microscopy")), "{names:?}");
        assert!(names.contains(&("Nonlocality", "Bell inequalities")), "{names:?}");
    }

    #[test]
    fn a_name_of_one_word_is_not_found_in_its_relatives() {
        let all = all();
        let f = Finder::new(&all);
        assert_eq!(
            f.find(
                "The angle between two polar crystals, with the star of a compact domain. We integrate the equation."
            ),
            []
        );
        let oscillator =
            |text| f.find(text).iter().any(|m| all[m.concept as usize].label == "Quantum harmonic oscillator");
        assert!(
            oscillator("QuantumMechanics.HarmonicOscillator") && !oscillator("ClassicalMechanics.HarmonicOscillator")
        );
        let found = f.find("Symmetry, leptons and entropies");
        let labels: Vec<_> = found.iter().map(|m| all[m.concept as usize].label).collect();
        assert_eq!(labels, ["Symmetries", "Leptons", "Entropy"]);
    }

    #[test]
    fn broader_concepts_form_no_cycle() {
        let all = all();
        for start in 0..all.len() as u32 {
            let (mut seen, mut next) = (vec![], all[start as usize].broader.clone());
            while let Some(c) = next.pop() {
                assert_ne!(c, start, "{} is broader than itself", all[start as usize].label);
                if !seen.contains(&c) {
                    seen.push(c);
                    next.extend(&all[c as usize].broader);
                }
            }
        }
    }
}
