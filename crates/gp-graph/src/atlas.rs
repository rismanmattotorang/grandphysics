//! A finished map: every thing with its place, and every link with its evidence, in one block of bytes.
//!
//! The player reads the block into typed arrays without copying, and the same code here answers what is around a
//! thing and how two things are connected, in the browser and on the command line.

use crate::{Body, Hop, Layout, Net, Walk, arrange, communities, rank, route};

/// Lower bits: the kind, a number that only the maker of the map understands.
pub const KIND: u8 = 0b111;
/// Helpers, which seldom answer a question.
pub const MINOR: u8 = 1 << 3;
/// A proof that is not complete.
pub const OPEN: u8 = 1 << 4;
/// A heading or a container, which connects things without saying how.
pub const LOOSE: u8 = 1 << 5;

const MAGIC: [u8; 4] = *b"GPM1";
/// Bytes before the first column.
const HEAD: usize = 12 + 4 * 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub depth: u16,
    pub group: u16,
    pub flags: u8,
}

/// A link: both ends, its relation, and the line that shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tie {
    pub from: u32,
    pub to: u32,
    pub relation: u8,
    /// 0 where there is no line.
    pub line: u32,
}

/// How much each relation holds two things together, by its number.
pub type Strength = [f32; 8];

pub struct Atlas {
    strength: Strength,
    pub spots: Vec<Spot>,
    /// Sorted by their first end.
    pub ties: Vec<Tie>,
    out: Net,
    back: Net,
    /// Both directions, for what is near.
    near: Net,
}

/// What is around a thing, with places of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Around {
    pub things: Vec<u32>,
    pub places: Vec<Body>,
}

impl Atlas {
    /// Links to things or of relations that do not exist are left out.
    pub fn new(spots: Vec<Spot>, mut ties: Vec<Tie>, strength: Strength) -> Self {
        let n = spots.len();
        ties.retain(|t| (t.from.max(t.to) as usize) < n && t.relation < 8);
        ties.sort_by_key(|t| (t.from, t.to, t.relation));
        let out = Net::directed(n, ties.iter().map(|t| (t.from, t.to, 1.0)));
        let mut degree = vec![0u32; n];
        for t in &ties {
            degree[t.from as usize] += 1;
            degree[t.to as usize] += 1;
        }
        let rare = |i: u32| 1.0 / (2.0 + degree[i as usize] as f32).ln();
        let near = Net::undirected(
            n,
            ties.iter().map(|t| (t.from, t.to, strength[t.relation as usize] * rare(t.from).min(rare(t.to)))),
        );
        Self { back: out.reversed(), out, near, spots, ties, strength }
    }

    /// Little-endian: a magic word, the numbers of things and links, the strengths, then each column on its own. The links come as
    /// the first link of each thing, then the other ends, then the relation in the top byte over the line.
    pub fn to_bytes(&self) -> Vec<u8> {
        let (n, m) = (self.spots.len(), self.ties.len());
        let mut b = Vec::with_capacity(HEAD + n * 21 + m * 8);
        b.extend(MAGIC);
        b.extend((n as u32).to_le_bytes());
        b.extend((m as u32).to_le_bytes());
        self.strength.iter().for_each(|s| b.extend(s.to_le_bytes()));
        for f in [|s: &Spot| s.x, |s: &Spot| s.y, |s: &Spot| s.r] {
            self.spots.iter().for_each(|s| b.extend(f(s).to_le_bytes()));
        }
        let mut first = vec![0u32; n + 1];
        self.ties.iter().for_each(|t| first[t.from as usize + 1] += 1);
        (0..n).for_each(|i| first[i + 1] += first[i]);
        first.iter().for_each(|f| b.extend(f.to_le_bytes()));
        self.ties.iter().for_each(|t| b.extend(t.to.to_le_bytes()));
        self.ties.iter().for_each(|t| b.extend((u32::from(t.relation) << 24 | t.line.min(0xff_ffff)).to_le_bytes()));
        self.spots.iter().for_each(|s| b.extend(s.depth.to_le_bytes()));
        self.spots.iter().for_each(|s| b.extend(s.group.to_le_bytes()));
        self.spots.iter().for_each(|s| b.push(s.flags));
        b
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let broken = || "this is not a whole map".to_owned();
        let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
        if b.get(..4) != Some(&MAGIC) {
            return Err(broken());
        }
        let n = word(4).ok_or_else(broken)? as usize;
        let m = word(8).ok_or_else(broken)? as usize;
        let size = n.checked_mul(21).and_then(|s| s.checked_add(m.checked_mul(8)?)?.checked_add(HEAD + 4));
        if size != Some(b.len()) {
            return Err(broken());
        }
        // The size is right, so every place below is inside.
        let u32s = |at: usize, k: usize| {
            b[at..at + 4 * k].chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        };
        let u16s = |at: usize| b[at..at + 2 * n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
        let f = |k: usize| u32s(HEAD + 4 * n * k, n).map(f32::from_bits);
        let first: Vec<u32> = u32s(HEAD + 12 * n, n + 1).collect();
        if first[0] != 0 || first[n] as usize != m || first.windows(2).any(|w| w[0] > w[1]) {
            return Err(broken());
        }
        let links = HEAD + 4 + 16 * n;
        let (ends, tags) = (u32s(links, m), u32s(links + 4 * m, m));
        let froms = (0..n).flat_map(|i| std::iter::repeat_n(i as u32, (first[i + 1] - first[i]) as usize));
        let ties: Vec<Tie> = froms
            .zip(ends)
            .zip(tags)
            .map(|((from, to), tag)| Tie { from, to, relation: (tag >> 24) as u8, line: tag & 0xff_ffff })
            .collect();
        if ties.iter().any(|t| t.to as usize >= n) {
            return Err(broken());
        }
        let small = links + 8 * m;
        let spots = f(0)
            .zip(f(1))
            .zip(f(2))
            .zip(u16s(small))
            .zip(u16s(small + 2 * n))
            .zip(&b[small + 4 * n..])
            .map(|(((((x, y), r), depth), group), &flags)| Spot { x, y, r, depth, group, flags })
            .collect();
        let mut strength = Strength::default();
        strength.iter_mut().zip(u32s(12, 8)).for_each(|(s, v)| *s = f32::from_bits(v));
        Ok(Self::new(spots, ties, strength))
    }

    /// The most telling way between two things: short, and not through what everything touches.
    pub fn way(&self, from: u32, to: u32) -> Option<Vec<Hop>> {
        route(&self.out, &self.back, from, to, |i| {
            let flags = self.spots[i as usize].flags;
            // Helpers and headings connect everything with everything.
            let extra = if flags & MINOR > 0 {
                4.0
            } else if flags & LOOSE > 0 {
                2.0
            } else {
                0.0
            };
            Some(1.0 + extra + (1.0 + self.near.degree(i) as f32 / 8.0).ln())
        })
    }

    /// The link of one step of a way, the one with the strongest relation if there are several.
    pub fn tie(&self, from: u32, hop: Hop) -> Option<&Tie> {
        let (a, b) = if hop.forward { (from, hop.to) } else { (hop.to, from) };
        let first = self.ties.partition_point(|t| (t.from, t.to) < (a, b));
        let same = self.ties[first..].iter().take_while(|t| (t.from, t.to) == (a, b));
        same.max_by(|x, y| self.strength[x.relation as usize].total_cmp(&self.strength[y.relation as usize]))
    }

    /// Up to `most` things around one, the nearest first, with new places. Near is where a walk that keeps coming
    /// back to the thing is found most often, so a neighbour that everything has counts less than a rare one.
    pub fn around(&self, thing: u32, most: usize, set: &Layout) -> Around {
        if thing as usize >= self.spots.len() {
            return Around { things: vec![], places: vec![] };
        }
        let heat = rank(&self.near, &[(thing, 1.0)], Walk { damping: 0.6, until: 1e-6, steps: 40 });
        let mut things: Vec<u32> = (0..heat.len() as u32)
            .filter(|&i| heat[i as usize] > 0.0 && (i == thing || self.spots[i as usize].flags & MINOR == 0))
            .collect();
        things.sort_unstable_by(|&a, &b| {
            (b == thing).cmp(&(a == thing)).then(heat[b as usize].total_cmp(&heat[a as usize])).then(a.cmp(&b))
        });
        things.truncate(most.max(1));
        let mut at: Vec<(u32, u32)> = things.iter().copied().zip(0..).collect();
        at.sort_unstable();
        let place = |i: u32| at.binary_search_by_key(&i, |p| p.0).ok().map(|k| at[k].1);
        let links = things
            .iter()
            .zip(0..)
            .flat_map(|(&i, a)| self.near.near(i).filter_map(move |(j, w)| Some((a, place(j)?, w))));
        let links: Vec<_> = links.filter(|l| l.0 < l.1).map(|(a, b, w)| (a, b, w.max(0.3))).collect();
        let net = Net::undirected(things.len(), links);
        let radius = |k: usize| {
            if k == 0 { 16.0 } else { 5.0 + 9.0 * (heat[things[k] as usize] / heat[things[0] as usize]).sqrt() as f32 }
        };
        let mut places = arrange(&net, &communities(&net, 1.0), radius, set);
        // The thing itself stands in the middle.
        let middle = places[0];
        places.iter_mut().for_each(|p| (p.x, p.y) = (p.x - middle.x, p.y - middle.y));
        Around { things, places }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> Atlas {
        // A row of six, and a hub 6 that knows all of them.
        let spots = (0..7).map(|i| Spot { x: i as f32, y: -1.5, r: 2.0, depth: i, group: 1, flags: u8::from(i == 6) });
        let tie = |from, to, relation| Tie { from, to, relation, line: 40 + from };
        let row = (0..5).map(|i| tie(i, i + 1, 0));
        Atlas::new(spots.collect(), row.chain((0..6).map(|i| tie(i, 6, 1))).chain([tie(0, 99, 0)]).collect(), [1.0; 8])
    }

    #[test]
    fn a_map_comes_back_from_its_bytes() {
        let a = atlas();
        let b = a.to_bytes();
        let c = Atlas::from_bytes(&b).unwrap();
        assert_eq!((&a.spots, &a.ties), (&c.spots, &c.ties));
        assert_eq!(a.ties.len(), 11, "a link to nowhere is left out");
        for broken in [&b[..b.len() - 1], &b[1..], &[]] {
            assert!(Atlas::from_bytes(broken).is_err());
        }
        let mut wrong = b.clone();
        wrong[HEAD + 4 + 16 * 7..][..4].copy_from_slice(&77u32.to_le_bytes());
        assert!(Atlas::from_bytes(&wrong).is_err(), "a link to nowhere");
    }

    #[test]
    fn a_way_names_its_links() {
        let a = atlas();
        let way = a.way(2, 0).unwrap();
        assert_eq!(way, [Hop { to: 1, forward: false }, Hop { to: 0, forward: false }]);
        assert_eq!(a.tie(2, way[0]), Some(&Tie { from: 1, to: 2, relation: 0, line: 41 }));
    }

    #[test]
    fn what_is_around_begins_with_the_thing_in_the_middle() {
        let found = atlas().around(0, 4, &Layout::default());
        assert_eq!((found.things[0], found.things.len()), (0, 4));
        assert!(found.things.contains(&1) && !found.things.contains(&5));
        assert_eq!((found.places[0].x, found.places[0].y), (0.0, 0.0));
    }
}
