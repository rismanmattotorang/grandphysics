//! Measures the graph work on the real library: `cargo run --release -p gp-know --example graph [out.svg]`, run in
//! the project folder. Louvain as Nafs-Aql has it runs beside ours on the same links, as a check and a comparison.

use gp_graph::{Layout, Net};
use std::collections::HashMap;
use std::time::Instant;

fn timed<T>(what: &str, f: impl Fn() -> T) -> T {
    // The middle of three, so that one slow run does not count.
    let mut ms = vec![];
    let mut out = None;
    for _ in 0..3 {
        let t = Instant::now();
        out = Some(f());
        ms.push(t.elapsed().as_secs_f64() * 1e3);
    }
    ms.sort_by(f64::total_cmp);
    println!("{what:<44} {:>9.1} ms", ms[1]);
    out.unwrap()
}

fn main() -> anyhow::Result<()> {
    let k = gp_know::Knowledge::open(".".as_ref())?;
    if let Some(path) = std::env::args().nth(1) {
        return draw(&k.map(), &path);
    }
    let n = k.graph().nodes.len();
    println!("{n} things, {} links", k.graph().edges.len());
    let net = k.net();
    let pairs: Vec<(usize, usize, f64)> =
        net.links().filter(|l| l.0 < l.1).map(|(a, b, w)| (a as usize, b as usize, f64::from(w))).collect();
    let theirs = timed("groups, Nafs-Aql", || nafs_aql::louvain(n, &pairs));
    let ours = timed("groups", || gp_graph::communities(&net, 1.0).widest(n));
    let theirs: Vec<u32> = theirs.into_iter().map(|g| g as u32).collect();
    println!(
        "  modularity: Nafs-Aql {:.4}, here {:.4}",
        gp_graph::modularity(&net, &theirs),
        gp_graph::modularity(&net, &ours)
    );
    let uses = k.uses();
    timed("weight (PageRank)", || gp_graph::rank(&uses, &[], Default::default()));
    timed("depth", || gp_graph::depths(&uses));
    let levels = gp_graph::communities(&net, 1.0);
    timed("places for everything", || {
        gp_graph::arrange(&net, &levels, |_| 3.0, &Layout { room: 26.0, gap: 2.0, ..Layout::default() })
    });
    // What the player lays out when somebody looks at one thing.
    let some = 60;
    let small = Net::undirected(some, net.links().filter(|l| l.0 < some as u32 && l.1 < some as u32));
    timed("places for 60 things", || {
        gp_graph::arrange(&small, &gp_graph::communities(&small, 1.0), |_| 8.0, &Layout::default())
    });
    timed("way between two things", || k.way("scene:harmonic-oscillator", "scene:blackbody"));
    timed("open proofs and what they carry", || k.open_proofs());
    let g = timed("graph for export", || k.export());
    println!("  findings against the ontology: {}", timed("check against the ontology", || g.validate()).len());
    for (f, _) in gp_graph::FORMATS {
        let s = timed(&format!("export {f}"), || g.write(f).unwrap());
        println!("  {:.1} MB", s.len() as f64 / 1e6);
    }
    let m = timed("the whole map", || k.map());
    println!(
        "  {} groups, modularity {:.3}, deepest chain {}",
        m.groups.len(),
        m.modularity,
        m.atlas.spots.iter().map(|s| s.depth).max().unwrap_or(0)
    );
    for g in m.groups.iter().take(24) {
        println!("  {:>5} {}", g.size, g.name);
    }
    let mut top: Vec<usize> = (0..n).collect();
    top.sort_by(|a, b| m.weight[*b].total_cmp(&m.weight[*a]));
    let bytes = timed("the map as bytes", || m.atlas.to_bytes());
    println!("  {:.1} MB", bytes.len() as f64 / 1e6);
    timed("read it back", || gp_graph::Atlas::from_bytes(&bytes).unwrap());
    let thing = k.graph().get("scene:harmonic-oscillator").unwrap();
    timed("60 things around one", || m.atlas.around(thing, 60, &Layout::default()));
    println!(
        "most weight: {}",
        top.iter().take(12).map(|&i| k.graph().nodes[i].title.as_str()).collect::<Vec<_>>().join(", ")
    );
    for o in k.open_proofs().iter().take(5) {
        println!("open: {} carries {}", o.name, o.carries);
    }
    for (a, b) in [("scene:harmonic-oscillator", "scene:quantum-oscillator"), ("scene:blackbody", "scene:twin-paradox")]
    {
        println!("{a}");
        for w in k.way(a, b).unwrap_or_default() {
            println!("  {} {}", w.relation, w.title);
        }
    }
    Ok(())
}

/// A quick look without the player.
fn draw(m: &gp_know::Map, path: &str) -> anyhow::Result<()> {
    let mut far: Vec<f32> = m.atlas.spots.iter().map(|s| s.x.hypot(s.y)).collect();
    far.sort_by(f32::total_cmp);
    let r = far[far.len() * 995 / 1000] * 1.05;
    println!("radius: half {:.0}, 99.5 % {r:.0}, all {:.0}", far[far.len() / 2], far[far.len() - 1]);
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='1200' height='1200' viewBox='{0} {0} {1} {1}'><rect x='{0}' y='{0}' width='{1}' height='{1}' fill='#0b0e14'/>",
        -r,
        2.0 * r
    );
    for p in &m.atlas.spots {
        s += &format!(
            "<circle cx='{:.0}' cy='{:.0}' r='{:.1}' fill='hsl({},70%,62%)'/>",
            p.x,
            p.y,
            p.r.max(r / 600.0),
            u32::from(p.group) * 47 % 360
        );
    }
    for g in m.groups.iter().take(40) {
        let name = g.name.replace('&', "&amp;");
        s += &format!(
            "<text x='{:.0}' y='{:.0}' fill='white' font-size='{:.0}' text-anchor='middle' font-family='sans-serif'>{name}</text>",
            g.x,
            g.y,
            r / 50.0
        );
    }
    std::fs::write(path, s + "</svg>")?;
    Ok(())
}

/// `louvain` and `one_level` from `nafs-kb/src/graph.rs` of Nafs-Aql (Apache-2.0), word for word.
mod nafs_aql {
    use super::HashMap;

    /// Louvain community detection (Blondel et al. 2008) on an undirected weighted graph of `n` nodes. Returns a community
    /// index per node, numbered from 0 by size (largest first). Deterministic: nodes are visited in index order.
    pub fn louvain(n: usize, edges: &[(usize, usize, f64)]) -> Vec<usize> {
        // `node_of[i]`: the current super-node of original node i.
        let mut node_of: Vec<usize> = (0..n).collect();
        let mut level_edges: Vec<(usize, usize, f64)> = edges.iter().filter(|e| e.0 < n && e.1 < n).copied().collect();
        let mut m = n;
        loop {
            let comm = one_level(m, &level_edges);
            let distinct = {
                let mut c = comm.clone();
                c.sort_unstable();
                c.dedup();
                c.len()
            };
            for x in node_of.iter_mut() {
                *x = comm[*x];
            }
            if distinct == m {
                break;
            }
            // Aggregate: communities become nodes, edge weights summed (self-loops keep internal weight).
            let mut agg: HashMap<(usize, usize), f64> = HashMap::new();
            for &(a, b, w) in &level_edges {
                let (x, y) = (comm[a].min(comm[b]), comm[a].max(comm[b]));
                *agg.entry((x, y)).or_default() += w;
            }
            level_edges = agg.into_iter().map(|((a, b), w)| (a, b, w)).collect();
            level_edges.sort_by_key(|e| (e.0, e.1));
            m = distinct;
        }
        // Renumber by size, largest first.
        let mut size: HashMap<usize, usize> = HashMap::new();
        for &c in &node_of {
            *size.entry(c).or_default() += 1;
        }
        let mut order: Vec<(usize, usize)> = size.into_iter().collect();
        order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let rank: HashMap<usize, usize> = order.iter().enumerate().map(|(i, (c, _))| (*c, i)).collect();
        node_of.into_iter().map(|c| rank[&c]).collect()
    }

    /// One Louvain pass: local moves until no node improves modularity; communities numbered 0..k densely.
    fn one_level(n: usize, edges: &[(usize, usize, f64)]) -> Vec<usize> {
        let mut adj: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        let mut k = vec![0.0f64; n];
        let mut m2 = 0.0;
        for &(a, b, w) in edges {
            if a == b {
                k[a] += 2.0 * w;
                m2 += 2.0 * w;
                adj[a].push((a, 2.0 * w));
                continue;
            }
            adj[a].push((b, w));
            adj[b].push((a, w));
            k[a] += w;
            k[b] += w;
            m2 += 2.0 * w;
        }
        let mut comm: Vec<usize> = (0..n).collect();
        if m2 == 0.0 {
            return comm;
        }
        let mut tot = k.clone();
        let mut improved = true;
        let mut rounds = 0;
        while improved && rounds < 50 {
            improved = false;
            rounds += 1;
            for i in 0..n {
                let ci = comm[i];
                let mut w_to: HashMap<usize, f64> = HashMap::new();
                for &(j, w) in &adj[i] {
                    if j != i {
                        *w_to.entry(comm[j]).or_default() += w;
                    }
                }
                tot[ci] -= k[i];
                let gain = |c: usize, wic: f64| wic - tot[c] * k[i] / m2;
                let mut best = (ci, gain(ci, *w_to.get(&ci).unwrap_or(&0.0)));
                let mut cands: Vec<(usize, f64)> = w_to.into_iter().collect();
                cands.sort_by_key(|x| x.0);
                for (c, wic) in cands {
                    let g = gain(c, wic);
                    if g > best.1 + 1e-12 {
                        best = (c, g);
                    }
                }
                tot[best.0] += k[i];
                if best.0 != ci {
                    comm[i] = best.0;
                    improved = true;
                }
            }
        }
        let mut ids: HashMap<usize, usize> = HashMap::new();
        comm.iter()
            .map(|c| {
                let l = ids.len();
                *ids.entry(*c).or_insert(l)
            })
            .collect()
    }
}
