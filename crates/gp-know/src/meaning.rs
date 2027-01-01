//! Meaning without a running model: one fixed vector a word, averaged over a text.
//!
//! The table comes from `potion-base-8M` (Model2Vec, MIT), which distils a sentence encoder into its vocabulary.
//! Looking words up takes microseconds, so the whole library is embedded when the program starts. `data/make.py`
//! writes the table.

use std::collections::HashMap;

pub struct Meaning {
    ids: HashMap<&'static str, u32>,
    dim: usize,
    scale: Vec<f32>,
    rows: &'static [u8],
}

static TABLE: &[u8] = include_bytes!("../data/words.bin");

impl Default for Meaning {
    fn default() -> Self {
        let number = |at: usize| u32::from_le_bytes(TABLE[at..at + 4].try_into().expect("four bytes")) as usize;
        let (n, dim, len) = (number(0), number(4), number(8));
        let text = std::str::from_utf8(&TABLE[12..12 + len]).expect("the table holds UTF-8 words");
        let at = 12 + len;
        let scale = TABLE[at..at + 4 * n].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        Self { ids: text.lines().zip(0..).collect(), dim, scale, rows: &TABLE[at + 4 * n..] }
    }
}

impl Meaning {
    /// The unit vector of a text in one byte a number, or nothing when no word is known.
    pub fn of(&self, text: &str) -> Option<Vec<i8>> {
        let mut sum = vec![0f32; self.dim];
        let mut known = false;
        for word in text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            self.pieces(word, |id| {
                known = true;
                let row = &self.rows[id as usize * self.dim..][..self.dim];
                let s = self.scale[id as usize];
                sum.iter_mut().zip(row).for_each(|(a, b)| *a += s * f32::from(*b as i8));
            });
        }
        let norm = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
        // A unit vector of this many dimensions has no entry near 1, so the scale leaves room for it.
        (known && norm > 0.0)
            .then(|| sum.iter().map(|x| (x / norm * UNIT).clamp(-127.0, 127.0).round() as i8).collect())
    }

    /// WordPiece: the longest known start of the word, then the longest known rest, as the encoder's own tokenizer does.
    fn pieces(&self, word: &str, mut emit: impl FnMut(u32)) {
        let mut found = vec![];
        let (mut rest, mut first) = (word, true);
        while !rest.is_empty() {
            let mut hit = None;
            for end in (1..=rest.len()).rev().filter(|&e| rest.is_char_boundary(e)) {
                let id = if first {
                    self.ids.get(&rest[..end])
                } else {
                    self.ids.get(format!("##{}", &rest[..end]).as_str())
                };
                if let Some(id) = id {
                    hit = Some((*id, end));
                    break;
                }
            }
            // A word with an unknown part means nothing to the table.
            let Some((id, end)) = hit else { return };
            found.push(id);
            rest = &rest[end..];
            first = false;
        }
        found.into_iter().for_each(&mut emit);
    }
}

const UNIT: f32 = 300.0;

/// The cosine of two vectors of [`Meaning::of`].
pub fn cosine(a: &[i8], b: &[i8]) -> f32 {
    let dot: i32 = a.iter().zip(b).map(|(x, y)| i32::from(*x) * i32::from(*y)).sum();
    dot as f32 / (UNIT * UNIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_words_are_near() {
        let m = Meaning::default();
        let c = |a: &str, b: &str| cosine(&m.of(a).unwrap(), &m.of(b).unwrap());
        assert!((c("damped oscillator", "damped oscillator") - 1.0).abs() < 0.03);
        assert!(
            c("friction slows a swing", "damped pendulum motion") > c("friction slows a swing", "quark mixing matrix")
        );
        assert!(m.of("∀ ∃").is_none());
    }
}
