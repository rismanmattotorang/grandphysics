//! Analytics, layout and export of knowledge graphs.
//!
//! This crate starts from the graph code of Nafs-Aql (<https://github.com/rismanmattotorang/nafsaql>, commit
//! 64461a1ae80b03a48cebf0f693a8191d4a18c10c, Apache-2.0, see `LICENSE-NAFS-AQL`). Each part says what it took and
//! what changed. Nafs-Aql draws up to 48 things out of the graph of a few documents. Here a library has tens of
//! thousands, so the algorithms work on flat arrays, and the layout goes from coarse to fine.
//!
//! Nothing here reads files or knows physics. Every result is the same on every run and with any number of threads.

mod atlas;
mod community;
mod export;
mod layout;
mod order;
mod rank;
mod route;

pub use atlas::{Around, Atlas, KIND, LOOSE, MINOR, OPEN, Spot, Strength, Tie};
pub use community::{Levels, communities, modularity};
pub use export::{FORMATS, Graph, Link, Ontology, Relation, Thing, Type, Violation};
pub use layout::{Body, Layout, arrange, place, spread};
pub use order::{depths, groups_of_cycles, reach};
pub use rank::{Walk, rank};
pub use route::{Hop, route};

/// Links as flat arrays: the neighbours of `i` are `to[at[i]..at[i + 1]]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    at: Vec<u32>,
    to: Vec<u32>,
    weight: Vec<f32>,
}

impl Net {
    /// Links in the direction that they are given in. Links between the same two things become one, with the sum of
    /// the weights. Links to numbers that do not exist are left out.
    pub fn directed(n: usize, links: impl IntoIterator<Item = (u32, u32, f32)>) -> Self {
        let mut all: Vec<_> = links.into_iter().filter(|l| (l.0 as usize) < n && (l.1 as usize) < n).collect();
        all.sort_unstable_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
        all.dedup_by(|b, a| {
            let same = (a.0, a.1) == (b.0, b.1);
            if same {
                a.2 += b.2;
            }
            same
        });
        let mut at = vec![0u32; n + 1];
        for l in &all {
            at[l.0 as usize + 1] += 1;
        }
        for i in 0..n {
            at[i + 1] += at[i];
        }
        Self { at, to: all.iter().map(|l| l.1).collect(), weight: all.iter().map(|l| l.2).collect() }
    }

    /// Links that hold both ways. A link from a thing to itself is left out.
    pub fn undirected(n: usize, links: impl IntoIterator<Item = (u32, u32, f32)>) -> Self {
        Self::directed(n, links.into_iter().filter(|l| l.0 != l.1).flat_map(|(a, b, w)| [(a, b, w), (b, a, w)]))
    }

    pub fn reversed(&self) -> Self {
        Self::directed(self.len(), self.links().map(|(a, b, w)| (b, a, w)))
    }

    pub fn len(&self) -> usize {
        self.at.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The neighbours of a thing, with the weight of each link.
    pub fn near(&self, i: u32) -> impl Iterator<Item = (u32, f32)> + '_ {
        let r = self.at[i as usize] as usize..self.at[i as usize + 1] as usize;
        self.to[r.clone()].iter().copied().zip(self.weight[r].iter().copied())
    }

    pub fn degree(&self, i: u32) -> usize {
        (self.at[i as usize + 1] - self.at[i as usize]) as usize
    }

    pub fn links(&self) -> impl Iterator<Item = (u32, u32, f32)> + '_ {
        (0..self.len() as u32).flat_map(|i| self.near(i).map(move |(j, w)| (i, j, w)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_between_the_same_things_become_one() {
        let n = Net::undirected(3, [(0, 1, 1.0), (1, 0, 2.0), (1, 2, 1.0), (2, 2, 9.0), (2, 7, 1.0)]);
        assert_eq!(n.links().collect::<Vec<_>>(), [(0, 1, 3.0), (1, 0, 3.0), (1, 2, 1.0), (2, 1, 1.0)]);
        assert_eq!((n.len(), n.degree(1)), (3, 2));
        assert_eq!(n.reversed(), n);
    }
}
