//! How much weight the rest of the graph gives to a thing (PageRank), from everywhere or as seen from some things.
//!
//! From `ppr` in `nafs-kb/src/index.rs` of Nafs-Aql, which walks between passages and terms. Changed: one net with
//! weights in place of two kinds of things, and the walk stops when it has settled instead of after 20 steps.

use crate::Net;

#[derive(Clone, Copy, Debug)]
pub struct Walk {
    /// How often the walk goes on, rather than back to its start.
    pub damping: f64,
    /// Stop when a step moves less than this in all.
    pub until: f64,
    pub steps: usize,
}

impl Default for Walk {
    fn default() -> Self {
        Self { damping: 0.85, until: 1e-9, steps: 200 }
    }
}

/// The chance to find the walk at each thing. It starts at `seeds`, or anywhere when there are none.
pub fn rank(net: &Net, seeds: &[(u32, f64)], walk: Walk) -> Vec<f64> {
    let n = net.len();
    if n == 0 {
        return vec![];
    }
    let mut start = vec![0.0; n];
    for &(i, w) in seeds.iter().filter(|s| (s.0 as usize) < n) {
        start[i as usize] += w.max(0.0);
    }
    let sum: f64 = start.iter().sum();
    if sum > 0.0 {
        start.iter_mut().for_each(|x| *x /= sum)
    } else {
        start.fill(1.0 / n as f64)
    }
    // Read along the links that come in, so that each thing is written once.
    let back = net.reversed();
    let out: Vec<f64> = (0..n as u32).map(|i| net.near(i).map(|l| f64::from(l.1)).sum()).collect();
    let mut at = start.clone();
    let mut share = vec![0.0; n];
    for _ in 0..walk.steps {
        // What stands on a thing without links out has nowhere to go and returns to the start.
        let mut lost = 0.0;
        for i in 0..n {
            share[i] = if out[i] > 0.0 { at[i] / out[i] } else { 0.0 };
            lost += if out[i] > 0.0 { 0.0 } else { at[i] };
        }
        let home = 1.0 - walk.damping + walk.damping * lost;
        let mut moved = 0.0;
        for i in 0..n {
            let come: f64 = back.near(i as u32).map(|(j, w)| share[j as usize] * f64::from(w)).sum();
            let new = home * start[i] + walk.damping * come;
            moved += (new - at[i]).abs();
            at[i] = new;
        }
        if moved < walk.until {
            break;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_even_and_a_star_has_its_weight_in_the_middle() {
        let ring = Net::directed(4, [(0, 1, 1.0), (1, 2, 1.0), (2, 3, 1.0), (3, 0, 1.0)]);
        assert!(rank(&ring, &[], Walk::default()).iter().all(|x| (x - 0.25).abs() < 1e-9));
        let star = Net::directed(4, [(1, 0, 1.0), (2, 0, 1.0), (3, 0, 1.0)]);
        let r = rank(&star, &[], Walk::default());
        assert!((r.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(r[0] > 2.0 * r[1], "{r:?}");
    }

    #[test]
    fn seen_from_one_thing_what_is_near_counts() {
        let line = Net::undirected(5, [(0, 1, 1.0), (1, 2, 1.0), (2, 3, 1.0), (3, 4, 1.0)]);
        let r = rank(&line, &[(0, 1.0)], Walk::default());
        assert!(r[1] > r[2] && r[2] > r[3] && r[3] > r[4], "{r:?}");
    }
}
