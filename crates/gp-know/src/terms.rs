//! Text to terms: lower case, English stems, and identifiers split into their words.
//!
//! The approach follows the analyzer of Nafs-Aql (`nafs-kb/src/index.rs`, commit 30b3d65, Apache-2.0), rewritten for
//! Lean names: `hasDerivAt_momentum` gives `has`, `deriv`, `momentum`, and the whole name stays a term of its own.

use rust_stemmers::{Algorithm, Stemmer};

/// Words that carry no physics. They would otherwise decide which passage matches a question in plain words.
const STOP: &[&str] = &[
    "a", "about", "all", "also", "an", "and", "any", "are", "as", "at", "be", "been", "but", "by", "can", "do", "does",
    "each", "for", "from", "has", "have", "how", "i", "if", "in", "into", "is", "it", "its", "let", "me", "must", "my",
    "no", "not", "of", "on", "or", "our", "same", "so", "such", "than", "that", "the", "their", "them", "then",
    "there", "these", "they", "this", "to", "us", "was", "we", "what", "when", "where", "which", "while", "who", "why",
    "will", "with", "without", "you", "your",
];

pub struct Terms(Stemmer);

impl Default for Terms {
    fn default() -> Self {
        Self(Stemmer::create(Algorithm::English))
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || ('\u{2080}'..='\u{209c}').contains(&c)
}

/// The words of a text and of the identifiers in it, each with its byte offset.
pub fn words(text: &str) -> Vec<(usize, &str)> {
    let mut out = vec![];
    let mut start = None;
    let mut before = None;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if !is_word(c) {
            if let Some(s) = start.take() {
                out.push((s, &text[s..i]));
            }
            before = None;
            continue;
        }
        let next = chars.peek().map(|n| n.1);
        // `massWeight`, and the last capital of `FLRWMetric`.
        let edge = c.is_uppercase()
            && before.is_some_and(|b: char| {
                b.is_lowercase() || (b.is_uppercase() && next.is_some_and(|n| n.is_lowercase() && n != 's'))
            });
        if let (true, Some(s)) = (edge, start) {
            out.push((s, &text[s..i]));
            start = None;
        }
        start = start.or(Some(i));
        before = Some(c);
    }
    if let Some(s) = start {
        out.push((s, &text[s..]));
    }
    out
}

impl Terms {
    pub fn stem(&self, word: &str) -> String {
        let w: String = word.trim_matches('\'').chars().flat_map(char::to_lowercase).map(plain).collect();
        let w = w.strip_suffix("'s").unwrap_or(&w);
        if w.is_ascii() { self.0.stem(w).into_owned() } else { w.to_owned() }
    }

    /// Every term in order, with repeats and without stop words.
    pub fn of(&self, text: &str) -> Vec<String> {
        words(text)
            .into_iter()
            .filter(|(_, w)| !STOP.contains(&w.to_lowercase().as_str()))
            .map(|(_, w)| self.stem(w))
            .filter(|w| !w.is_empty())
            .collect()
    }
}

/// Letters with accents match the plain ones, so that `Schrodinger` finds `Schrödinger`.
pub fn plain(c: char) -> char {
    match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' | 'ø' => 'o',
        'ù'..='ü' => 'u',
        '’' => '\'',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_split_into_words_and_question_words_go() {
        let t = Terms::default();
        assert_eq!(t.of("HarmonicOscillator.trajectory_energy"), ["harmon", "oscil", "trajectori", "energi"]);
        assert_eq!(t.of("Why does the Schrödinger equation hold?"), ["schroding", "equat", "hold"]);
        assert_eq!(t.of("FLRWMetric"), ["flrw", "metric"]);
        assert_eq!(t.of("the Sᵥₙ of Poincaré's sphere"), ["sᵥₙ", "poincar", "sphere"]);
    }
}
