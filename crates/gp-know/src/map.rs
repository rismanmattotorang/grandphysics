//! The whole graph as a picture and as a subject of study: groups, weight, depth, places, and ways between things.

use crate::graph::{Kind, Relation};
use crate::{Knowledge, Node};
use gp_graph::{Atlas, Layout, Net, Spot, Tie, Walk};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// A part of the library that hangs together more closely than with the rest.
#[derive(Clone, Debug, Serialize)]
pub struct Group {
    pub name: String,
    pub size: u32,
    pub x: f32,
    pub y: f32,
    /// How far its things reach from the middle.
    pub r: f32,
}

pub struct Map {
    pub atlas: Atlas,
    pub groups: Vec<Group>,
    /// How clearly the groups stand apart, where 0 is chance.
    pub modularity: f64,
    /// For each thing, the share of all attention that ends there when it follows `uses`. The average is 1.
    pub weight: Vec<f32>,
}

/// What a page needs beside the bytes of the atlas.
#[derive(Serialize)]
pub struct Names<'a> {
    kinds: [&'static str; 4],
    /// How each relation reads from its start and from its end.
    relations: [(&'static str, &'static str); 7],
    groups: Vec<Group>,
    /// The id and, where the id does not hold it, the title.
    things: Vec<(&'a str, &'a str)>,
}

/// A step on the way between two things.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Way {
    /// How the step reads, such as `uses` or `drawn by`.
    pub relation: &'static str,
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub shown_in: String,
}

/// A statement whose proof is not complete, and what stands on it.
#[derive(Clone, Debug, Serialize)]
pub struct Open<'a> {
    pub name: &'a str,
    pub source: &'a str,
    pub line: u32,
    /// How many declarations use it, directly or through others.
    pub carries: usize,
}

/// How strongly each relation holds two things together, in the order of [`Relation`].
const STRENGTH: gp_graph::Strength = [1.0, 3.0, 3.0, 0.7, 0.4, 1.0, 0.4, 0.0];

/// `ClassicalMechanics` as people write it.
fn spaced(folder: &str) -> String {
    // Folders whose names say too little without the one above.
    match folder {
        "General" => return "General relativity".to_owned(),
        "ForMathlib" => return "More mathematics".to_owned(),
        _ => {}
    }
    let c: Vec<char> = folder.chars().collect();
    let small = |j: usize| c.get(j).is_some_and(|c| c.is_lowercase());
    let mut out = String::new();
    for (i, &ch) in c.iter().enumerate() {
        if i > 0 && ch.is_uppercase() && (small(i - 1) || small(i + 1)) {
            out.push(' ');
            if small(i + 1) {
                out.extend(ch.to_lowercase());
                continue;
            }
        }
        out.push(ch);
    }
    out
}

fn flags(n: &Node) -> u8 {
    let mark = |yes: bool, flag: u8| if yes { flag } else { 0 };
    n.kind as u8
        | mark(n.minor, gp_graph::MINOR)
        | mark(n.open, gp_graph::OPEN)
        | mark(n.kind == Kind::Doc, gp_graph::LOOSE)
}

impl Knowledge {
    /// `uses` links only, from what uses to what is used.
    pub fn uses(&self) -> Net {
        let uses = self.graph.edges.iter().filter(|e| e.relation == Relation::Uses);
        Net::directed(self.graph.nodes.len(), uses.map(|e| (e.from, e.to, 1.0)))
    }

    /// Every link, in both directions. A link to something that everything uses holds less.
    pub fn net(&self) -> Net {
        let g = &self.graph;
        let rare = |n: u32| 1.0 / (2.0 + g.degree(n) as f32).ln();
        Net::undirected(
            g.nodes.len(),
            g.edges.iter().map(|e| (e.from, e.to, 3.0 * STRENGTH[e.relation as usize] * rare(e.from).min(rare(e.to)))),
        )
    }

    pub fn map(&self) -> Map {
        let n = self.graph.nodes.len();
        let net = self.net();
        let uses = self.uses();
        let ((levels, modularity, group), (weight, depth)) = rayon::join(
            || {
                let levels = gp_graph::communities(&net, 1.0);
                let group = levels.widest(n);
                (levels, gp_graph::modularity(&net, &group), group)
            },
            || (gp_graph::rank(&uses, &[], Walk::default()), gp_graph::depths(&uses)),
        );
        let weight: Vec<f32> = weight.iter().map(|w| (w * n as f64) as f32).collect();
        let radius = |i: usize| 2.0 + 2.2 * weight[i].sqrt().min(12.0);
        let places = gp_graph::arrange(
            &net,
            &levels,
            radius,
            &Layout { room: 26.0, gap: 2.0, pull: 0.08, group_pull: 0.05, ..Layout::default() },
        );
        let spots: Vec<Spot> = (0..n)
            .map(|i| Spot {
                x: places[i].x,
                y: places[i].y,
                r: places[i].r,
                depth: depth[i].min(u32::from(u16::MAX)) as u16,
                group: group[i].min(u32::from(u16::MAX)) as u16,
                flags: flags(&self.graph.nodes[i]),
            })
            .collect();
        let groups = self.groups(&spots, &weight);
        Map { groups, atlas: Atlas::new(spots, self.ties(), STRENGTH), modularity, weight }
    }

    fn ties(&self) -> Vec<Tie> {
        let tie = |e: &crate::Edge| Tie { from: e.from, to: e.to, relation: e.relation as u8, line: e.line };
        self.graph.edges.iter().map(tie).collect()
    }

    /// Names each group after the folder that holds most of it.
    fn groups(&self, spots: &[Spot], weight: &[f32]) -> Vec<Group> {
        let k = spots.iter().map(|s| s.group as usize + 1).max().unwrap_or(0);
        let mut members: Vec<Vec<u32>> = vec![vec![]; k];
        spots.iter().zip(0..).for_each(|(s, i)| members[s.group as usize].push(i));
        let mut taken: HashSet<String> = HashSet::new();
        members
            .iter()
            .map(|m| {
                let mut count: HashMap<&str, usize> = HashMap::new();
                let mut files = 0;
                for &i in m {
                    let node = &self.graph.nodes[i as usize];
                    if matches!(node.kind, Kind::Declaration | Kind::Doc) {
                        files += 1;
                        let path = node.source.trim_end_matches(".lean");
                        // `Physlib/Optics/Basic.lean` counts for `Physlib/Optics` and for itself.
                        for (at, _) in path.match_indices('/').skip(1).chain([(path.len(), "")]) {
                            *count.entry(&path[..at]).or_default() += 1;
                        }
                    }
                }
                // The deepest folder that still holds more than half.
                let best = count
                    .iter()
                    .filter(|(_, c)| 2 * **c > files)
                    .max_by_key(|(p, c)| (p.matches('/').count(), **c, **p));
                // Without one, the largest folder of physics.
                let wide = || count.iter().filter(|(p, _)| p.matches('/').count() == 1).max_by_key(|(p, c)| (**c, **p));
                let mut name = match best.or_else(wide) {
                    Some((path, _)) if path.starts_with("scripts") => "Tools for Lean".to_owned(),
                    Some((path, _)) => {
                        let parts: Vec<&str> = path.split('/').skip(1).filter(|p| *p != "Basic").collect();
                        let mut last: Vec<_> =
                            parts[parts.len().saturating_sub(2)..].iter().map(|p| spaced(p)).collect();
                        last.dedup();
                        last.join(", ")
                    }
                    None => "Concepts of physics".to_owned(),
                };
                // Two groups can share a folder. The folder below it that the group has most of tells them apart,
                // and then its definition with the most weight.
                if taken.contains(&name) {
                    let root = best.map_or("", |b| b.0);
                    let below = count.iter().filter(|(p, _)| {
                        p.starts_with(root) && p.matches('/').count() == root.matches('/').count() + 1
                    });
                    let below =
                        below.max_by_key(|(p, c)| (**c, **p)).map(|(p, _)| spaced(p.rsplit('/').next().unwrap_or(p)));
                    let heavy = m
                        .iter()
                        .filter(|i| self.graph.nodes[**i as usize].major)
                        .max_by(|a, b| weight[**a as usize].total_cmp(&weight[**b as usize]).then(b.cmp(a)));
                    let title = heavy
                        .map(|&i| self.graph.nodes[i as usize].title.rsplit('.').next().unwrap_or_default().to_owned());
                    let more = [below, title]
                        .into_iter()
                        .flatten()
                        .filter(|m| !name.ends_with(m.as_str()))
                        .map(|m| format!("{name}, {m}"))
                        .find(|n| !taken.contains(n));
                    name = more.unwrap_or(name);
                }
                taken.insert(name.clone());
                let size = m.len() as f32;
                let (x, y) =
                    m.iter().map(|&i| &spots[i as usize]).fold((0.0, 0.0), |a, s| (a.0 + s.x / size, a.1 + s.y / size));
                let far = m.iter().map(|&i| &spots[i as usize]).map(|s| (s.x - x).powi(2) + (s.y - y).powi(2));
                Group { name, size: m.len() as u32, x, y, r: (far.sum::<f32>() / size).sqrt() }
            })
            .collect()
    }

    /// The names of everything on the map, for a page that shows it. The places are in [`Atlas::to_bytes`].
    pub fn names(&self, map: &Map) -> Names<'_> {
        let things = self.graph.nodes.iter().map(|n| {
            // The id of a declaration already holds its name.
            let title = if n.id.strip_prefix("decl:") == Some(&n.title) { "" } else { &n.title };
            (n.id.as_str(), title)
        });
        Names {
            kinds: [Kind::Declaration, Kind::Doc, Kind::Scene, Kind::Concept].map(Kind::name),
            relations: Relation::ALL.map(|(r, _)| r.words()),
            groups: map.groups.clone(),
            things: things.collect(),
        }
    }

    /// The most telling way between two things: short, and not through what everything touches.
    pub fn way(&self, from: &str, to: &str) -> Option<Vec<Way>> {
        let g = &self.graph;
        let (mut at, to) = (g.get(from)?, g.get(to)?);
        let spots = g.nodes.iter().map(|n| Spot { flags: flags(n), ..Spot::default() }).collect();
        let atlas = Atlas::new(spots, self.ties(), STRENGTH);
        let mut out = vec![];
        for hop in atlas.way(at, to)? {
            let tie = atlas.tie(at, hop)?;
            let (relation, _) = Relation::ALL[tie.relation as usize];
            let node = &g.nodes[hop.to as usize];
            let words = relation.words();
            out.push(Way {
                relation: if hop.forward { words.0 } else { words.1 },
                id: node.id.clone(),
                kind: node.kind,
                title: node.title.clone(),
                shown_in: self.shown_in(&crate::Edge { from: tie.from, to: tie.to, relation, line: tie.line }),
            });
            at = hop.to;
        }
        Some(out)
    }

    /// Statements with an open proof, those that carry the most first.
    pub fn open_proofs(&self) -> Vec<Open<'_>> {
        let used_by = self.uses().reversed();
        let nodes = self.graph.nodes.iter().zip(0..).filter(|(n, _)| n.open);
        let mut all: Vec<_> = nodes
            .map(|(n, i)| Open {
                name: &n.title,
                source: &n.source,
                line: n.line.unwrap_or(0),
                carries: gp_graph::reach(&used_by, i).len(),
            })
            .collect();
        all.sort_by(|a, b| b.carries.cmp(&a.carries).then(a.name.cmp(b.name)));
        all
    }

    /// The graph in the form that [`gp_graph::Graph::write`] exports, with its ontology and the evidence of each link.
    pub fn export(&self) -> gp_graph::Graph {
        use gp_graph::{Link, Ontology, Thing, Type};
        let types = [
            (Kind::Declaration, "A definition, theorem or other declaration of a Lean library", None),
            (Kind::Doc, "A section of a Lean file that its author explained", Some("schema:CreativeWork")),
            (Kind::Scene, "A simulation that runs in GrandPhysics", Some("schema:SoftwareApplication")),
            (Kind::Concept, "A concept of the Physics Subject Headings (PhySH)", Some("skos:Concept")),
        ];
        let relations = Relation::ALL.map(|(r, definition)| {
            let names = |kinds: &[Kind]| kinds.iter().map(|k| k.name().to_owned()).collect();
            let (from, to) = r.joins();
            gp_graph::Relation {
                name: r.name().into(),
                definition: definition.into(),
                from: names(from),
                to: names(to),
            }
        });
        let source = |n: &Node| n.line.map_or(n.source.clone(), |l| format!("{}:{l}", n.source));
        gp_graph::Graph {
            name: "physics".into(),
            ontology: Ontology {
                types: types.map(|(k, d, wider)| Type { name: k.name().into(), definition: d.into(), wider }).into(),
                relations: relations.into(),
            },
            things: self
                .graph
                .nodes
                .iter()
                .map(|n| Thing {
                    id: n.id.clone(),
                    name: n.title.clone(),
                    kind: n.kind.name().into(),
                    about: n.text.clone(),
                    source: source(n),
                })
                .collect(),
            links: self
                .graph
                .edges
                .iter()
                .map(|e| Link { from: e.from, to: e.to, relation: e.relation as u32, evidence: self.shown_in(e) })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;
    use std::sync::Arc;

    #[test]
    fn scenes_and_concepts_make_a_map_without_a_library() {
        let k = Knowledge::new(Arc::new(Library::default()));
        let m = k.map();
        assert_eq!(m.atlas.spots.len(), k.graph().nodes.len());
        assert!(m.atlas.spots.iter().all(|s| s.x.is_finite() && s.y.is_finite()));
        assert_eq!(m.groups.iter().map(|g| g.size as usize).sum::<usize>(), m.atlas.spots.len());
        let g = k.export();
        assert_eq!(g.validate(), []);
        assert!(k.open_proofs().is_empty());
    }
}
