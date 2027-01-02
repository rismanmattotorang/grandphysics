//! Places for the things of a graph, so that what belongs together stands together.
//!
//! The forces are those of `drawGraph` in `nafs-web/assets/app.js` of Nafs-Aql: springs along links, a push between
//! all things, room for each circle, and a pull towards the middle of the picture and of each group. Changed: the
//! push between far things is taken from a tree (Barnes and Hut 1986), which costs n log n in place of n²; circles
//! find their neighbours on a grid; a large graph is laid out group by group and then thing by thing; and a thing
//! that many others use is not torn apart by them, because a spring gets weaker with the links at its ends.

use crate::{Levels, Net};
#[cfg(feature = "threads")]
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    /// Radius of its circle.
    pub r: f32,
    /// How much room it takes, where a single thing takes 1.
    pub mass: f32,
    /// It keeps its place.
    pub fixed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// The room between neighbours. Everything else scales with it.
    pub room: f32,
    pub steps: usize,
    /// Pull towards the middle of the picture. The push between things balances it where each thing has
    /// `room² / (5 · pull)` for itself, however many there are.
    pub pull: f32,
    /// Pull towards the middle of the group.
    pub group_pull: f32,
    /// Free space between two circles.
    pub gap: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Self { room: 95.0, steps: 300, pull: 0.02, group_pull: 0.012, gap: 16.0 }
    }
}

/// A cell farther away than this many times its width acts as one thing.
const FAR: f32 = 1.1;

/// Runs `f` for each index and writes what it returns, in parallel where there are threads.
fn each<T: Send>(out: &mut [T], f: impl Fn(usize) -> T + Sync) {
    #[cfg(feature = "threads")]
    if out.len() > 512 {
        out.par_iter_mut().with_min_len(256).enumerate().for_each(|(i, o)| *o = f(i));
        return;
    }
    out.iter_mut().enumerate().for_each(|(i, o)| *o = f(i));
}

/// Even places around the middle, without chance: each next one turns by the golden angle.
pub fn spread(n: usize, room: f32) -> Vec<(f32, f32)> {
    let turn = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n)
        .map(|i| (i as f32, 0.6 * room * (i as f32 + 0.5).sqrt()))
        .map(|(i, r)| (r * (i * turn).cos(), r * (i * turn).sin()))
        .collect()
}

/// A node of the tree: a square with the middle and the number of the things in it.
#[derive(Clone, Copy, Default)]
struct Cell {
    x: f32,
    y: f32,
    mass: f32,
    width: f32,
    /// The first of its four children, or 0 for a leaf.
    child: u32,
    /// The things of a leaf: a range in the sorted order.
    from: u32,
    to: u32,
}

struct Tree {
    cells: Vec<Cell>,
    order: Vec<u32>,
}

impl Tree {
    fn new(at: &[(f32, f32)], mass: &[f32]) -> Self {
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for p in at {
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
        let width = (hi.0 - lo.0).max(hi.1 - lo.1).max(1e-3) * 1.0001;
        let mut order: Vec<u32> = (0..at.len() as u32).collect();
        let mut cells = vec![Cell { width, to: at.len() as u32, ..Cell::default() }];
        let mut buffer = vec![];
        // Each entry: a cell, its lower corner, and how deep it is.
        let mut work = vec![(0usize, lo, 0u32)];
        while let Some((c, lo, depth)) = work.pop() {
            let Cell { width, from, to, .. } = cells[c];
            let here = &mut order[from as usize..to as usize];
            let (mut x, mut y, mut m) = (0.0, 0.0, 0.0);
            for &i in here.iter() {
                let w = mass[i as usize];
                x += at[i as usize].0 * w;
                y += at[i as usize].1 * w;
                m += w;
            }
            (cells[c].x, cells[c].y, cells[c].mass) = (x / m.max(1e-9), y / m.max(1e-9), m);
            if here.len() <= 8 || depth > 24 {
                continue;
            }
            let half = width / 2.0;
            let quarter = |i: u32| {
                let p = at[i as usize];
                (p.0 >= lo.0 + half) as usize + 2 * (p.1 >= lo.1 + half) as usize
            };
            let mut count = [0usize; 5];
            here.iter().for_each(|&i| count[quarter(i) + 1] += 1);
            (0..4).for_each(|q| count[q + 1] += count[q]);
            buffer.clear();
            buffer.extend_from_slice(here);
            let mut next = count;
            for &i in &buffer {
                let q = quarter(i);
                here[next[q]] = i;
                next[q] += 1;
            }
            let child = cells.len() as u32;
            cells[c].child = child;
            for q in 0..4 {
                let (a, b) = (from + count[q] as u32, from + count[q + 1] as u32);
                cells.push(Cell { width: half, from: a, to: b, ..Cell::default() });
                if b > a {
                    work.push((
                        child as usize + q,
                        (lo.0 + half * (q % 2) as f32, lo.1 + half * (q / 2) as f32),
                        depth + 1,
                    ));
                }
            }
        }
        Self { cells, order }
    }

    /// The push `k · mass / d` of all other things on thing `i`.
    fn push(&self, at: &[(f32, f32)], mass: &[f32], i: usize, k: f32) -> (f32, f32) {
        let (px, py) = at[i];
        let (mut fx, mut fy) = (0.0, 0.0);
        let mut add = |x: f32, y: f32, m: f32| {
            let (dx, dy) = (px - x, py - y);
            let d2 = dx * dx + dy * dy + 0.01;
            fx += dx * m / d2;
            fy += dy * m / d2;
        };
        let mut stack = [0u32; 128];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let c = &self.cells[stack[top] as usize];
            let (dx, dy) = (px - c.x, py - c.y);
            if c.width * c.width * FAR * FAR < dx * dx + dy * dy {
                add(c.x, c.y, c.mass);
            } else if c.child == 0 {
                for &j in &self.order[c.from as usize..c.to as usize] {
                    if j as usize != i {
                        add(at[j as usize].0, at[j as usize].1, mass[j as usize]);
                    }
                }
            } else {
                for q in 0..4 {
                    if self.cells[c.child as usize + q].mass > 0.0 {
                        stack[top] = c.child + q as u32;
                        top += 1;
                    }
                }
            }
        }
        (fx * k, fy * k)
    }
}

/// Cells for finding what is close, the things of each in one array.
struct Grid {
    width: f32,
    lo: (f32, f32),
    across: usize,
    down: usize,
    at: Vec<u32>,
    of: Vec<u32>,
}

impl Grid {
    fn new(at: &[(f32, f32)], width: f32) -> Self {
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for p in at {
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
        // Never more than about four cells a thing, however far one of them has run away.
        let most = (4.0 * at.len() as f32).sqrt().max(1.0);
        let width = width.max((hi.0 - lo.0) / most).max((hi.1 - lo.1) / most).max(1e-3);
        let (across, down) = (((hi.0 - lo.0) / width) as usize + 1, ((hi.1 - lo.1) / width) as usize + 1);
        let cell = |p: &(f32, f32)| ((p.1 - lo.1) / width) as usize * across + ((p.0 - lo.0) / width) as usize;
        let mut first = vec![0u32; across * down + 1];
        at.iter().for_each(|p| first[cell(p) + 1] += 1);
        (0..across * down).for_each(|i| first[i + 1] += first[i]);
        let mut next = first.clone();
        let mut of = vec![0; at.len()];
        for (p, i) in at.iter().zip(0..) {
            let c = cell(p);
            of[next[c] as usize] = i;
            next[c] += 1;
        }
        Self { width, lo, across, down, at: first, of }
    }

    fn near(&self, p: (f32, f32)) -> impl Iterator<Item = u32> + '_ {
        let (x, y) = (((p.0 - self.lo.0) / self.width) as usize, ((p.1 - self.lo.1) / self.width) as usize);
        (y.saturating_sub(1)..=(y + 1).min(self.down - 1)).flat_map(move |y| {
            let row = y * self.across;
            let r = self.at[row + x.saturating_sub(1)]..self.at[row + (x + 1).min(self.across - 1) + 1];
            self.of[r.start as usize..r.end as usize].iter().copied()
        })
    }
}

/// Moves the bodies from where they are until they rest. `group` may be empty. `warm` from 0 to 1 says how far
/// things may still go: 1 for a fresh start, little when the places are nearly right.
pub fn place(net: &Net, group: &[u32], bodies: &mut [Body], set: &Layout, warm: f32) {
    let n = bodies.len();
    if n == 0 || bodies.iter().all(|b| b.fixed) {
        return;
    }
    let scale = set.room / 95.0;
    // Nafs-Aql gives each thing an equal part of the picture and a push of a fifth of it.
    let push = set.room * set.room / 5.0;
    let groups = group.iter().max().map_or(0, |m| *m as usize + 1);
    let widest = bodies.iter().map(|b| b.r).fold(0.0, f32::max);
    let links: Vec<f32> = (0..n as u32).map(|i| net.degree(i) as f32).collect();
    let mass: Vec<f32> = bodies.iter().map(|b| b.mass).collect();
    let mut at: Vec<(f32, f32)> = bodies.iter().map(|b| (b.x, b.y)).collect();
    let mut speed = vec![(0.0f32, 0.0f32); n];
    let mut new = speed.clone();
    let fixed = bodies.iter().any(|b| b.fixed);
    for step in 0..set.steps {
        let heat = warm * (1.0 - step as f32 / set.steps as f32);
        let tree = Tree::new(&at, &mass);
        // Circles need room only when things are nearly in place.
        let crowd = (heat < 0.5).then(|| Grid::new(&at, 2.0 * widest + set.gap));
        let mut middle = vec![(0.0f32, 0.0f32, 0.0f32); groups];
        for (&g, p) in group.iter().zip(&at) {
            let m = &mut middle[g as usize];
            *m = (m.0 + p.0, m.1 + p.1, m.2 + 1.0);
        }
        let limit = 12.0 * scale * heat.max(0.02) * (n as f32 / 48.0).sqrt().clamp(1.0, 8.0);
        each(&mut new, |i| {
            if bodies[i].fixed {
                return (0.0, 0.0);
            }
            let p = at[i];
            let mut v = speed[i];
            let (x, y) = tree.push(&at, &mass, i, push);
            v.0 += x;
            v.1 += y;
            for (j, w) in net.near(i as u32) {
                let (j, q) = (j as usize, at[j as usize]);
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                let rest = (95.0 - (w * 6.0).min(30.0)) * scale;
                // Nafs-Aql's 0.02 belongs to things with about three links.
                let stiff = 0.06 / links[i].min(links[j]).clamp(3.0, 30.0);
                // A hub follows its many neighbours slowly, and they follow it.
                let share = (2.0 * links[j] / (links[i] + links[j])).min(1.0);
                let f = (d - rest) * stiff * share * w.min(3.0);
                v.0 += dx / d * f;
                v.1 += dy / d * f;
            }
            if let Some(grid) = &crowd {
                for j in grid.near(p) {
                    let j = j as usize;
                    let (dx, dy) = (p.0 - at[j].0, p.1 - at[j].1);
                    let d2 = dx * dx + dy * dy;
                    let least = bodies[i].r + bodies[j].r + set.gap;
                    if j != i && d2 < least * least {
                        let d = d2.sqrt();
                        // Two things on one spot part in a direction that depends on their numbers.
                        let (ux, uy) = if d > 1e-3 {
                            (dx / d, dy / d)
                        } else {
                            ((i as f32).cos() * if i < j { 1.0 } else { -1.0 }, (j as f32).sin())
                        };
                        v.0 += ux * (least - d) * 0.5;
                        v.1 += uy * (least - d) * 0.5;
                    }
                }
            }
            // A pinned picture has its middle already.
            let pull = if fixed { 0.1 * set.pull } else { set.pull };
            v.0 -= p.0 * pull;
            v.1 -= p.1 * pull;
            if let Some(&g) = group.get(i) {
                let m = middle[g as usize];
                if m.2 > 1.0 {
                    v.0 += (m.0 / m.2 - p.0) * set.group_pull;
                    v.1 += (m.1 / m.2 - p.1) * set.group_pull;
                }
            }
            // Cut by length, so that the cut does not turn the way.
            let length = (v.0 * v.0 + v.1 * v.1).sqrt();
            if length > limit { (v.0 / length * limit, v.1 / length * limit) } else { v }
        });
        for i in 0..n {
            at[i] = (at[i].0 + new[i].0, at[i].1 + new[i].1);
            speed[i] = (new[i].0 * 0.6, new[i].1 * 0.6);
        }
    }
    for (b, p) in bodies.iter_mut().zip(at) {
        (b.x, b.y) = p;
    }
}

/// Places for a whole graph: the widest groups first, then what is in them, down to the single things.
pub fn arrange(net: &Net, levels: &Levels, radius: impl Fn(usize) -> f32, set: &Layout) -> Vec<Body> {
    // The nets of the groups, from fine to coarse, with how many things each group holds.
    let mut nets = vec![net.clone()];
    let mut sizes = vec![vec![1f32; net.len()]];
    for of in &levels.of {
        let k = of.iter().max().map_or(0, |m| *m as usize + 1);
        let last = nets.last().expect("one net");
        let between = last.links().map(|(a, b, w)| (of[a as usize], of[b as usize], w)).filter(|l| l.0 != l.1);
        let coarse = Net::directed(k, between);
        let mut size = vec![0.0; k];
        of.iter().zip(&sizes[sizes.len() - 1]).for_each(|(&g, s)| size[g as usize] += s);
        nets.push(coarse);
        sizes.push(size);
    }
    let mut above: Option<Vec<Body>> = None;
    for (depth, (net, size)) in nets.iter().zip(&sizes).enumerate().rev() {
        let group: &[u32] = levels.of.get(depth).map_or(&[], |g| g.as_slice());
        let single = depth == 0;
        // A group takes the room of its things, in units of what a group of this level has on average.
        let mean = sizes[0].len() as f32 / net.len().max(1) as f32;
        let m = |i: usize| if single { 1.0 } else { size[i] / mean };
        let r = |i: usize| if single { radius(i) } else { 0.5 * set.room * size[i].sqrt() };
        let mut bodies: Vec<Body> = match &above {
            None => spread(net.len(), set.room * mean.sqrt())
                .into_iter()
                .enumerate()
                .map(|(i, (x, y))| Body { x, y, r: r(i), mass: m(i), fixed: false })
                .collect(),
            Some(above) => {
                // The members of a group start around its middle, in the room that it has.
                let mut k = vec![0usize; above.len()];
                let mut count = vec![0usize; above.len()];
                group.iter().for_each(|&g| count[g as usize] += 1);
                (0..net.len())
                    .map(|i| {
                        let g = group[i] as usize;
                        let turn = std::f32::consts::PI * (3.0 - 5f32.sqrt());
                        let (a, d) = (k[g] as f32 * turn, above[g].r * ((k[g] as f32 + 0.5) / count[g] as f32).sqrt());
                        k[g] += 1;
                        Body {
                            x: above[g].x + d * a.cos(),
                            y: above[g].y + d * a.sin(),
                            r: r(i),
                            mass: m(i),
                            fixed: false,
                        }
                    })
                    .collect()
            }
        };
        let gap = if single { set.gap } else { 0.25 * set.room };
        // Groups are wide, so the room between two of them is that of their circles.
        let wide = if single { set.room } else { set.room * mean.sqrt() };
        let steps = if single && above.is_some() { set.steps / 2 } else { set.steps };
        let warm = if above.is_some() { 0.45 } else { 1.0 };
        place(net, group, &mut bodies, &Layout { room: wide, gap, steps, ..*set }, warm);
        above = Some(bodies);
    }
    above.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::communities;

    fn far(a: &Body, b: &Body) -> f32 {
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    /// Two full groups of ten with one link between them.
    fn two() -> Net {
        let full = |o: u32| (0..10).flat_map(move |i| (i + 1..10).map(move |j| (o + i, o + j, 1.0)));
        Net::undirected(20, full(0).chain(full(10)).chain([(0, 10, 1.0)]))
    }

    #[test]
    fn groups_stand_apart_and_circles_do_not_overlap() {
        let net = two();
        let b = arrange(&net, &communities(&net, 1.0), |_| 8.0, &Layout::default());
        let mean = |same: bool| {
            let pairs = (0..20).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|(i, j)| (i / 10 == j / 10) == same);
            let d: Vec<f32> = pairs.map(|(i, j)| far(&b[i], &b[j])).collect();
            d.iter().sum::<f32>() / d.len() as f32
        };
        assert!(mean(false) > 1.5 * mean(true), "{} {}", mean(false), mean(true));
        for i in 0..20 {
            for j in 0..i {
                assert!(far(&b[i], &b[j]) > 16.0, "{i} {j}");
            }
        }
        assert_eq!(b, arrange(&net, &communities(&net, 1.0), |_| 8.0, &Layout::default()), "the same on every run");
    }

    #[test]
    fn what_is_pinned_stays() {
        let mut b: Vec<Body> =
            spread(20, 50.0).into_iter().map(|(x, y)| Body { x, y, r: 5.0, mass: 1.0, fixed: false }).collect();
        b[3].fixed = true;
        let was = b[3];
        place(&two(), &[], &mut b, &Layout::default(), 1.0);
        assert_eq!(b[3], was);
        assert!(b.iter().all(|b| b.x.is_finite() && b.y.is_finite()));
    }

    #[test]
    fn the_tree_pushes_like_every_pair() {
        let at: Vec<(f32, f32)> =
            spread(3000, 30.0).iter().zip(0..).map(|(p, i)| (p.0 + (i % 7) as f32, p.1)).collect();
        let mass = vec![1.0; 3000];
        let tree = Tree::new(&at, &mass);
        let mut off = 0.0f32;
        for i in (0..3000).step_by(97) {
            let mut all = (0.0, 0.0);
            for (j, q) in at.iter().enumerate().filter(|(j, _)| *j != i) {
                let _ = j;
                let (dx, dy) = (at[i].0 - q.0, at[i].1 - q.1);
                let d2 = dx * dx + dy * dy + 0.01;
                all = (all.0 + dx / d2, all.1 + dy / d2);
            }
            let p = tree.push(&at, &mass, i, 1.0);
            off = off.max(
                ((p.0 - all.0).powi(2) + (p.1 - all.1).powi(2)).sqrt() / (1.0 + (all.0 * all.0 + all.1 * all.1).sqrt()),
            );
        }
        assert!(off < 0.05, "{off}");
    }
}
