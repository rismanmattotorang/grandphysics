//! How two things are connected.

use crate::Net;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// One step of a route: where it leads, and along which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hop {
    pub to: u32,
    /// The link goes from the last thing to this one, and not the other way round.
    pub forward: bool,
}

/// The easiest way between two things along links in either direction (Dijkstra). `cost` gives the price of a step
/// onto a thing, and `None` closes it. Without prices, the way through something that everything uses would
/// always be the shortest, and it explains nothing.
pub fn route(net: &Net, back: &Net, from: u32, to: u32, cost: impl Fn(u32) -> Option<f32>) -> Option<Vec<Hop>> {
    let n = net.len();
    if from as usize >= n || to as usize >= n {
        return None;
    }
    let mut best = vec![f32::INFINITY; n];
    let mut came: Vec<Option<(u32, bool)>> = vec![None; n];
    let mut next = BinaryHeap::from([(Reverse(Price(0.0)), from)]);
    best[from as usize] = 0.0;
    while let Some((Reverse(Price(d)), a)) = next.pop() {
        if a == to {
            break;
        }
        if d > best[a as usize] {
            continue;
        }
        for (b, forward) in net.near(a).map(|l| (l.0, true)).chain(back.near(a).map(|l| (l.0, false))) {
            let Some(c) = (if b == to { Some(1.0) } else { cost(b) }) else { continue };
            let new = d + c.max(0.0);
            if new < best[b as usize] {
                best[b as usize] = new;
                came[b as usize] = Some((a, forward));
                next.push((Reverse(Price(new)), b));
            }
        }
    }
    let mut hops = vec![];
    let mut at = to;
    while at != from {
        let (before, forward) = came[at as usize]?;
        hops.push(Hop { to: at, forward });
        at = before;
    }
    hops.reverse();
    Some(hops)
}

#[derive(PartialEq)]
struct Price(f32);

impl Eq for Price {}

impl Ord for Price {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for Price {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_goes_either_way_and_around_what_is_dear() {
        // 0 -> 1 <- 2 is short through the hub 1. 0 -> 3 -> 4 -> 2 is long and cheap.
        let net = Net::directed(6, [(0, 1), (2, 1), (0, 3), (3, 4), (4, 2)].map(|(a, b)| (a, b, 1.0)));
        let back = net.reversed();
        let short = route(&net, &back, 0, 2, |_| Some(1.0)).unwrap();
        assert_eq!(short, [Hop { to: 1, forward: true }, Hop { to: 2, forward: false }]);
        let cheap = route(&net, &back, 0, 2, |i| (i != 1).then_some(1.0)).unwrap();
        assert_eq!(cheap.iter().map(|h| h.to).collect::<Vec<_>>(), [3, 4, 2]);
        assert_eq!(route(&net, &back, 0, 5, |_| Some(1.0)), None);
        assert_eq!(route(&net, &back, 0, 0, |_| Some(1.0)), Some(vec![]));
    }
}
