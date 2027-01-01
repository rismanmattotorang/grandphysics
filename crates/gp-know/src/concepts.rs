//! Physics concepts, from the Physics Subject Headings of the American Physical Society (CC0 1.0).
//!
//! The names, their other names and their order from broad to narrow were written by physicists, so the graph does not
//! rest on a list of our own. A concept is linked to a text only where the text contains one of its names.

use crate::terms::{Terms, words};
use std::collections::HashMap;

pub struct Concept {
    /// The last part of the DOI `10.29172/…`.
    pub doi: &'static str,
    pub label: &'static str,
    pub other: Vec<&'static str>,
    pub broader: Vec<u32>,
    pub related: Vec<u32>,
}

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

/// Finds the names of concepts in text, longest first, by their stems.
pub struct Finder {
    by_first: HashMap<String, Vec<(Vec<String>, u32)>>,
}

impl Finder {
    pub fn new(concepts: &[Concept], terms: &Terms) -> Self {
        let mut by_first: HashMap<String, Vec<(Vec<String>, u32)>> = HashMap::new();
        for (c, id) in concepts.iter().zip(0..) {
            for name in std::iter::once(&c.label).chain(&c.other) {
                let stems: Vec<String> = words(name).iter().map(|(_, w)| terms.stem(w)).collect();
                // Short names such as `SANS` or `TEM` are everyday words or code when case is lost.
                let short = stems.len() == 1 && stems[0].chars().count() < 4;
                if let (Some(first), false) = (stems.first(), short) {
                    by_first.entry(first.clone()).or_default().push((stems, id));
                }
            }
        }
        by_first.values_mut().for_each(|v| v.sort_by_key(|(s, id)| (std::cmp::Reverse(s.len()), *id)));
        Self { by_first }
    }

    pub fn find(&self, text: &str, terms: &Terms) -> Vec<Mention> {
        let found: Vec<(usize, usize, String)> =
            words(text).into_iter().map(|(at, w)| (at, at + w.len(), terms.stem(w))).collect();
        let mut out: Vec<Mention> = vec![];
        let mut i = 0;
        while i < found.len() {
            let fits = |stems: &[String]| {
                i + stems.len() <= found.len() && stems.iter().zip(&found[i..]).all(|(a, b)| *a == b.2)
            };
            let hit = self.by_first.get(&found[i].2).and_then(|v| v.iter().find(|(s, _)| fits(s)));
            let Some((stems, concept)) = hit else {
                i += 1;
                continue;
            };
            let m = Mention { concept: *concept, start: found[i].0, end: found[i + stems.len() - 1].1 };
            if !out.iter().any(|o| o.concept == m.concept) {
                out.push(m);
            }
            i += stems.len();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_concept_is_found_by_any_of_its_names() {
        let (all, terms) = (all(), Terms::default());
        let f = Finder::new(&all, &terms);
        let text = "In FLRW models a harmonicOscillator meets Kerr microscopy and tests of Bell inequalities.";
        let names: Vec<_> =
            f.find(text, &terms).iter().map(|m| (all[m.concept as usize].label, &text[m.start..m.end])).collect();
        assert!(names.contains(&("Kerr effect", "Kerr microscopy")), "{names:?}");
        assert!(names.contains(&("Nonlocality", "Bell inequalities")), "{names:?}");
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
