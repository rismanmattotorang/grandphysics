//! The models worth running here, and which of them fit a machine.

use crate::Machine;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Tokens of conversation that the engine keeps by default.
pub const CONTEXT: usize = 8192;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSpec {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub about: String,
    /// On Hugging Face, with the exact revision, so that a file cannot change under its checksum.
    pub repo: String,
    pub revision: String,
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub license: String,
    pub parameters: String,
    /// How often the model runs its layers for one token.
    #[serde(default = "once")]
    pub passes: u32,
    pub kv_bytes_per_token: u64,
    /// Whether it gets tools. Some models were not trained for them, or do worse with them in our measurements.
    pub tools: bool,
    /// Percentages that the maker published for the full-precision model.
    pub scores: Vec<(String, f64)>,
    pub source: String,
}

fn once() -> u32 {
    1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    TooLarge,
    /// It runs, but it writes slower than most people read, or it leaves little memory for other programs.
    Slow,
    Good,
}

impl ModelSpec {
    /// Memory while it runs: the weights, one conversation, one more kept for reuse, and working space.
    pub fn memory(&self, context: usize) -> u64 {
        self.bytes + 2 * self.kv_bytes_per_token * context as u64 + 300_000_000
    }

    /// Tokens written per second. Every token reads all weights once in each pass, and the engine
    /// reaches about 70% of the bandwidth that the probe measures.
    pub fn speed(&self, m: &Machine) -> f64 {
        0.7 * m.bandwidth / (self.bytes * u64::from(self.passes)) as f64
    }

    pub fn fit(&self, m: &Machine) -> Fit {
        let share = self.memory(CONTEXT) as f64 / m.memory.max(1) as f64;
        if share > 0.7 {
            Fit::TooLarge
        } else if share > 0.5 || self.speed(m) < 3.0 {
            Fit::Slow
        } else {
            Fit::Good
        }
    }
}

/// Every model that GrandPhysics offers, best choice first.
pub fn all() -> &'static [ModelSpec] {
    static ALL: OnceLock<Vec<ModelSpec>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../models.json")).expect("models.json is tested"))
}

pub fn find(id: &str) -> Option<&'static ModelSpec> {
    all().iter().find(|m| m.id == id)
}

/// The models that run on this machine, best choice first.
pub fn for_machine(m: &Machine) -> Vec<(&'static ModelSpec, Fit)> {
    let mut list: Vec<_> = all().iter().map(|s| (s, s.fit(m))).filter(|(_, f)| *f != Fit::TooLarge).collect();
    // The sort is stable, so the order of the catalog decides between equals.
    list.sort_by_key(|(_, f)| std::cmp::Reverse(*f));
    list
}

/// The model to use when the learner has not chosen one. One with tools is better, and one without is better than none.
pub fn default_for(m: &Machine) -> Option<&'static ModelSpec> {
    let mut list = for_machine(m);
    let best = list.first()?.1;
    list.retain(|(_, fit)| *fit == best);
    list.iter().find(|(s, _)| s.tools).or_else(|| list.iter().min_by_key(|(s, _)| s.bytes)).map(|(s, _)| *s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(gb: u64, bandwidth: f64) -> Machine {
        Machine { cpu: "test".into(), cores: 4, memory: gb << 30, bandwidth, kernels: "avx2+fma".into() }
    }

    #[test]
    fn the_catalog_is_sound() {
        let mut ids: Vec<_> = all().iter().map(|m| &m.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all().len());
        for m in all() {
            assert!(m.sha256.len() == 64 && m.revision.len() == 40, "{}", m.id);
            assert!(m.source.starts_with("https://huggingface.co/"), "{}", m.id);
            assert!(m.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{}", m.id);
        }
    }

    #[test]
    fn the_default_follows_the_machine() {
        // A four-core desktop, a small laptop, and a machine that runs nothing here.
        assert_eq!(default_for(&machine(32, 19.5e9)).unwrap().id, "minicpm5-2b");
        assert_eq!(default_for(&machine(4, 10e9)).unwrap().id, "minicpm5-1b");
        assert!(default_for(&machine(1, 10e9)).is_none());
    }

    #[test]
    fn a_model_too_large_for_memory_is_not_listed() {
        let list = for_machine(&machine(8, 30e9));
        assert!(list.iter().all(|(m, _)| m.id != "openreasoning-14b"));
        assert!(list.windows(2).all(|w| w[0].1 >= w[1].1));
    }
}
