//! Groups of things that hang together more than chance explains (Louvain, Blondel et al. 2008).
//!
//! From `louvain` in `nafs-kb/src/graph.rs` of Nafs-Aql: the visiting order, the gain, the order of groups by size.
//! Changed: flat arrays in place of a hash map for each thing and round, a list of things worth another look in
//! place of full rounds, groups that fall apart are split, and the levels are kept because the layout uses them.

use crate::Net;

/// Groups of groups. `of[0]` gives the finest group of each thing, and each next level the group of each group.
#[derive(Clone, Debug, Default)]
pub struct Levels {
    pub of: Vec<Vec<u32>>,
}

impl Levels {
    /// The widest groups, numbered from 0 by size, the largest first.
    pub fn widest(&self, n: usize) -> Vec<u32> {
        let mut g: Vec<u32> = (0..n as u32).collect();
        for level in &self.of {
            g.iter_mut().for_each(|x| *x = level[*x as usize]);
        }
        by_size(&g)
    }
}

fn by_size(group: &[u32]) -> Vec<u32> {
    let k = group.iter().max().map_or(0, |m| *m as usize + 1);
    let mut size = vec![(0u32, 0u32); k];
    size.iter_mut().zip(0..).for_each(|(s, i)| s.1 = i);
    group.iter().for_each(|&g| size[g as usize].0 += 1);
    size.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut rank = vec![0u32; k];
    size.iter().zip(0..).for_each(|(s, i)| rank[s.1 as usize] = i);
    group.iter().map(|&g| rank[g as usize]).collect()
}

/// Louvain on links that hold both ways. `fine` above 1 gives smaller groups.
pub fn communities(net: &Net, fine: f64) -> Levels {
    let mut levels = Levels::default();
    let mut inside = vec![0.0; net.len()];
    let mut net = net.clone();
    loop {
        let (group, k) = one_level(&net, &inside, fine);
        if k == net.len() {
            return levels;
        }
        // Groups become things. What is inside a group stays with it.
        let mut next = vec![0.0; k];
        inside.iter().zip(&group).for_each(|(w, &g)| next[g as usize] += w);
        let mut between = vec![];
        for (a, b, w) in net.links() {
            let (x, y) = (group[a as usize], group[b as usize]);
            if x == y { next[x as usize] += f64::from(w) } else { between.push((x, y, w)) }
        }
        net = Net::directed(k, between);
        inside = next;
        levels.of.push(group);
    }
}

/// Moves things between groups until no move helps. Returns groups numbered without gaps, and how many there are.
fn one_level(net: &Net, inside: &[f64], fine: f64) -> (Vec<u32>, usize) {
    let n = net.len();
    let pull: Vec<f64> =
        (0..n as u32).map(|i| inside[i as usize] + net.near(i).map(|l| f64::from(l.1)).sum::<f64>()).collect();
    let all: f64 = pull.iter().sum();
    let mut group: Vec<u32> = (0..n as u32).collect();
    if all == 0.0 {
        return (group, n);
    }
    let mut total = pull.clone();
    // The links of one thing to each group. Only the groups in `touched` are not zero.
    let mut to = vec![0.0f64; n];
    let mut touched: Vec<u32> = vec![];
    let mut queue: std::collections::VecDeque<u32> = (0..n as u32).collect();
    let mut waits = vec![true; n];
    let mut budget = 50 * n;
    while let Some(i) = queue.pop_front() {
        waits[i as usize] = false;
        if budget == 0 {
            break;
        }
        budget -= 1;
        for (j, w) in net.near(i) {
            let g = group[j as usize];
            if to[g as usize] == 0.0 {
                touched.push(g);
            }
            to[g as usize] += f64::from(w);
        }
        let old = group[i as usize];
        let k = pull[i as usize];
        total[old as usize] -= k;
        let gain = |g: u32| to[g as usize] - fine * total[g as usize] * k / all;
        let mut best = (old, gain(old));
        touched.sort_unstable();
        for &g in &touched {
            let x = gain(g);
            if x > best.1 + 1e-12 {
                best = (g, x);
            }
        }
        total[best.0 as usize] += k;
        for g in touched.drain(..) {
            to[g as usize] = 0.0;
        }
        if best.0 != old {
            group[i as usize] = best.0;
            for (j, _) in net.near(i) {
                if group[j as usize] != best.0 && !std::mem::replace(&mut waits[j as usize], true) {
                    queue.push_back(j);
                }
            }
        }
    }
    connected(net, &group)
}

/// Splits groups whose parts no longer touch, which Louvain can leave behind (Traag et al. 2019).
fn connected(net: &Net, group: &[u32]) -> (Vec<u32>, usize) {
    let mut out = vec![u32::MAX; group.len()];
    let mut k = 0;
    let mut stack = vec![];
    for i in 0..group.len() as u32 {
        if out[i as usize] != u32::MAX {
            continue;
        }
        out[i as usize] = k;
        stack.push(i);
        while let Some(a) = stack.pop() {
            for (b, _) in net.near(a) {
                if out[b as usize] == u32::MAX && group[b as usize] == group[a as usize] {
                    out[b as usize] = k;
                    stack.push(b);
                }
            }
        }
        k += 1;
    }
    (out, k as usize)
}

/// How much more weight lies inside the groups than chance explains, from -0.5 to 1.
pub fn modularity(net: &Net, group: &[u32]) -> f64 {
    let k = group.iter().max().map_or(0, |m| *m as usize + 1);
    let (mut inside, mut total, mut all) = (vec![0.0; k], vec![0.0; k], 0.0);
    for (a, b, w) in net.links() {
        let (g, h, w) = (group[a as usize], group[b as usize], f64::from(w));
        all += w;
        total[g as usize] += w;
        if g == h {
            inside[g as usize] += w;
        }
    }
    if all == 0.0 {
        return 0.0;
    }
    inside.iter().zip(&total).map(|(i, t)| i / all - (t / all) * (t / all)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rings of `size` things, each joined to the next ring by one link.
    fn rings(k: u32, size: u32) -> Net {
        let mut l = vec![];
        for r in 0..k {
            for i in 0..size {
                for j in i + 1..size {
                    l.push((r * size + i, r * size + j, 1.0));
                }
            }
            l.push((r * size, ((r + 1) % k) * size + 1, 1.0));
        }
        Net::undirected((k * size) as usize, l)
    }

    #[test]
    fn cliques_are_found() {
        let net = rings(6, 5);
        let g = communities(&net, 1.0).widest(net.len());
        assert_eq!(g.iter().max(), Some(&5));
        assert!(g.chunks(5).all(|c| c.iter().all(|x| x == &c[0])), "{g:?}");
        assert!(modularity(&net, &g) > 0.7);
    }

    #[test]
    fn things_without_links_stay_alone_and_last() {
        let g = communities(&Net::undirected(5, [(3, 4, 1.0)]), 1.0).widest(5);
        assert_eq!(g[3], 0);
        assert_eq!(g[4], 0);
        assert_eq!(g[..3], [1, 2, 3]);
        assert_eq!(communities(&Net::undirected(0, []), 1.0).widest(0), [] as [u32; 0]);
    }
}
