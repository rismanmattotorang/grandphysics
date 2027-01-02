//! What stands on what: depth above the ground, and everything below or above a thing.

use crate::Net;

/// Things that reach each other belong to one group (Tarjan). A group never points at a later one.
pub fn groups_of_cycles(net: &Net) -> Vec<u32> {
    let n = net.len();
    let (mut number, mut low, mut group) = (vec![u32::MAX; n], vec![0u32; n], vec![u32::MAX; n]);
    let (mut count, mut groups) = (0, 0);
    let mut open: Vec<u32> = vec![];
    // Each entry is a thing and how many of its links were followed, in place of a deep call stack.
    let mut work: Vec<(u32, u32)> = vec![];
    for root in 0..n as u32 {
        if number[root as usize] != u32::MAX {
            continue;
        }
        work.push((root, 0));
        while let Some((i, k)) = work.pop() {
            let me = i as usize;
            if k == 0 {
                number[me] = count;
                low[me] = count;
                count += 1;
                open.push(i);
            }
            if let Some(&j) = net.to[net.at[me] as usize..net.at[me + 1] as usize].get(k as usize) {
                work.push((i, k + 1));
                if number[j as usize] == u32::MAX {
                    work.push((j, 0));
                } else if group[j as usize] == u32::MAX {
                    low[me] = low[me].min(number[j as usize]);
                }
                continue;
            }
            if low[me] == number[me] {
                while let Some(j) = open.pop() {
                    group[j as usize] = groups;
                    if j == i {
                        break;
                    }
                }
                groups += 1;
            }
            if let Some(&(parent, _)) = work.last() {
                low[parent as usize] = low[parent as usize].min(low[me]);
            }
        }
    }
    group
}

/// The longest way down from each thing, where a link points at what a thing rests on. Cycles count as one thing.
pub fn depths(net: &Net) -> Vec<u32> {
    let group = groups_of_cycles(net);
    let k = group.iter().max().map_or(0, |m| *m as usize + 1);
    let mut members: Vec<(u32, u32)> = group.iter().copied().zip(0..).collect();
    members.sort_unstable();
    let mut depth = vec![0u32; k];
    // Groups come in the order in which they were closed, so what a group points at is already known.
    for (g, i) in members {
        for (j, _) in net.near(i) {
            let h = group[j as usize];
            if h != g {
                depth[g as usize] = depth[g as usize].max(depth[h as usize] + 1);
            }
        }
    }
    group.iter().map(|&g| depth[g as usize]).collect()
}

/// Everything that can be reached from a thing, without itself.
pub fn reach(net: &Net, from: u32) -> Vec<u32> {
    let mut seen = vec![false; net.len()];
    seen[from as usize] = true;
    let mut out = vec![from];
    let mut i = 0;
    while let Some(&a) = out.get(i) {
        for (b, _) in net.near(a) {
            if !std::mem::replace(&mut seen[b as usize], true) {
                out.push(b);
            }
        }
        i += 1;
    }
    out.remove(0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_is_the_longest_way_down() {
        // 3 uses 2 and 0, 2 uses 1, 1 uses 0. 4 and 5 use each other and 3.
        let net = Net::directed(6, [(3, 2), (3, 0), (2, 1), (1, 0), (4, 5), (5, 4), (4, 3)].map(|(a, b)| (a, b, 1.0)));
        assert_eq!(depths(&net), [0, 1, 2, 3, 4, 4]);
        let g = groups_of_cycles(&net);
        assert_eq!(g[4], g[5]);
        assert_eq!(reach(&net, 2), [1, 0]);
        let mut above = reach(&net.reversed(), 1);
        above.sort_unstable();
        assert_eq!(above, [2, 3, 4, 5]);
    }

    #[test]
    fn a_long_chain_needs_no_deep_stack() {
        let n = 200_000;
        let net = Net::directed(n, (1..n as u32).map(|i| (i, i - 1, 1.0)));
        assert_eq!(depths(&net)[n - 1], n as u32 - 1);
    }
}
