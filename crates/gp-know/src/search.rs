//! Ranking: words, meaning and links, joined by rank.

use crate::graph::{Graph, Kind, Node};
use crate::meaning::{Meaning, cosine};
use crate::terms::Terms;
use rayon::prelude::*;
use std::collections::HashMap;

/// Which signals run, and how much each counts. Chosen on the `dev` half of `eval/questions.json`.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// The weight of meaning beside words.
    pub meaning: f32,
    /// Use the links between scenes and what they cite.
    pub links: bool,
    /// How much of a scene's score goes to what it cites. Scenes speak the language of learners, theorems do not.
    pub hub: f32,
    /// How much a definition, and one that a scene stands on, is preferred to a lemma that matches as well.
    pub major: f32,
    pub chosen: f32,
    pub k1: f32,
    pub b: f32,
    /// Weights of name, explanation, statement and place.
    pub fields: [f32; FIELDS],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            meaning: 1.0,
            links: true,
            hub: 0.5,
            major: 0.1,
            chosen: 0.15,
            k1: 1.2,
            b: 0.75,
            fields: [3.0, 2.0, 0.3, 0.7],
        }
    }
}

const FIELDS: usize = 4;
/// How many of the best by one signal are looked at.
const DEPTH: usize = 100;

/// How often each term stands in each field of a node.
type Counts = HashMap<String, [u8; FIELDS]>;

pub struct Search {
    postings: HashMap<String, Vec<(u32, [u8; FIELDS])>>,
    length: Vec<[f32; FIELDS]>,
    mean: [f32; FIELDS],
    vectors: Vec<Option<Vec<i8>>>,
}

pub struct Ask<'a> {
    pub text: &'a str,
    /// The scene on the stage.
    pub scene: Option<u32>,
    /// The concepts that the question names.
    pub named: &'a [u32],
}

/// What a question asks to see, from its own words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub scene: bool,
    pub theorem: bool,
}

const SCENE: &[&str] =
    &["scene", "simul", "anim", "visualis", "visual", "visualiz", "show", "demonstr", "play", "draw", "watch"];
const THEOREM: &[&str] = &["theorem", "lemma", "definit", "defin", "prove", "proof", "proven", "lean", "declar", "law"];

fn spoken(n: &Node) -> String {
    let name = crate::terms::words(&n.title).iter().map(|w| w.1).collect::<Vec<_>>().join(" ");
    match n.kind {
        // A name without an explanation still has the headings above it.
        Kind::Declaration if n.text.is_empty() => format!("{name}. {}", n.place),
        Kind::Concept => format!("{name}. {}", n.detail),
        _ => format!("{name}. {}", n.text.chars().take(600).collect::<String>()),
    }
}

impl Search {
    pub fn new(graph: &Graph, terms: &Terms, meaning: &Meaning) -> Self {
        let read: Vec<(Counts, [f32; FIELDS], Option<Vec<i8>>)> = graph
            .nodes
            .par_iter()
            .map(|n| {
                let mut counts = Counts::new();
                let mut length = [0.0; FIELDS];
                for (f, text) in [&n.title, &n.text, &n.detail, &n.place].into_iter().enumerate() {
                    for t in terms.of(text) {
                        let c = &mut counts.entry(t).or_default()[f];
                        *c = c.saturating_add(1);
                        length[f] += 1.0;
                    }
                }
                (counts, length, meaning.of(&spoken(n)))
            })
            .collect();
        let mut s = Self { postings: HashMap::new(), length: vec![], mean: [0.0; FIELDS], vectors: vec![] };
        for (id, (counts, length, vector)) in read.into_iter().enumerate() {
            counts.into_iter().for_each(|(t, c)| s.postings.entry(t).or_default().push((id as u32, c)));
            (0..FIELDS).for_each(|f| s.mean[f] += length[f]);
            s.length.push(length);
            s.vectors.push(vector);
        }
        let n = s.length.len().max(1) as f32;
        s.mean.iter_mut().for_each(|m| *m = (*m / n).max(1.0));
        s
    }

    /// BM25F: a term counts by how rare it is, and by the field that it stands in.
    fn by_words(&self, query: &[String], set: &Settings) -> Vec<f32> {
        let mut score = vec![0f32; self.length.len()];
        for t in query {
            let Some(found) = self.postings.get(t) else { continue };
            let (n, df) = (score.len() as f32, found.len() as f32);
            let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
            for (id, counts) in found {
                let length = &self.length[*id as usize];
                let tf: f32 = (0..FIELDS)
                    .map(|f| set.fields[f] * f32::from(counts[f]) / (1.0 - set.b + set.b * length[f] / self.mean[f]))
                    .sum();
                score[*id as usize] += idf * tf / (set.k1 + tf);
            }
        }
        score
    }

    /// How much of the question a node names, with rare words counting more.
    fn cover(&self, n: u32, query: &[String]) -> f32 {
        let (mut all, mut hit) = (0.0, 0.0);
        for t in query {
            let found = self.postings.get(t);
            let idf = (self.length.len() as f32 / (1.0 + found.map_or(0.0, |f| f.len() as f32))).ln().max(0.0);
            all += idf;
            hit += found.filter(|f| f.binary_search_by_key(&n, |p| p.0).is_ok()).map_or(0.0, |_| idf);
        }
        if all > 0.0 { hit / all } else { 0.0 }
    }

    fn by_meaning(&self, query: &[i8]) -> Vec<f32> {
        self.vectors.par_iter().map(|v| v.as_ref().map_or(0.0, |v| cosine(query, v))).collect()
    }

    /// Nodes from best to worst, with their scores.
    pub fn rank(&self, graph: &Graph, terms: &Terms, meaning: &Meaning, ask: &Ask, set: &Settings) -> Vec<(u32, f32)> {
        let Ask { text, scene, named } = *ask;
        let mut query = terms.of(text);
        query.sort();
        query.dedup();
        let has = |list: &[&str]| query.iter().any(|t| list.contains(&t.as_str()));
        let this = ["this", "here", "it", "these"];
        let on_stage =
            scene.is_some() && crate::terms::words(text).iter().any(|w| this.contains(&w.1.to_lowercase().as_str()));
        let intent = Intent { scene: has(SCENE) || on_stage, theorem: has(THEOREM) };
        // `show` and `scene` say what to look for, not what it is about.
        let topic: Vec<String> = query
            .iter()
            .filter(|t| {
                !(SCENE.contains(&t.as_str()) || ["lean", "theorem", "definit", "declar"].contains(&t.as_str()))
            })
            .cloned()
            .collect();
        if topic.is_empty() && scene.is_none() {
            return vec![];
        }
        let words = self.by_words(&topic, set);
        let near = meaning.of(&topic_text(text, terms)).filter(|_| set.meaning > 0.0).map(|q| self.by_meaning(&q));
        let join = |kinds: &[Kind]| -> HashMap<u32, f32> {
            let wanted = |n: u32| {
                let node = &graph.nodes[n as usize];
                // A concept says little by itself, so it has to be asked for by name.
                kinds.contains(&node.kind) && !node.minor && (node.kind != Kind::Concept || named.contains(&n))
            };
            let mut score: HashMap<u32, f32> = HashMap::new();
            for (list, weight) in std::iter::once((&words, 1.0)).chain(near.iter().map(|l| (l, set.meaning))) {
                let best = top(list, DEPTH, wanted);
                let (high, low) = (best.first().map_or(0.0, |b| b.1), best.last().map_or(0.0, |b| b.1) * 0.8);
                for (n, s) in best {
                    *score.entry(n).or_default() += weight * (s - low) / (high - low).max(f32::MIN_POSITIVE);
                }
            }
            score
        };
        let mut library = join(&[Kind::Declaration, Kind::Doc, Kind::Concept]);
        let mut scenes = join(&[Kind::Scene]);
        // "This" in a question means what is on the stage. Any other question may be about another scene.
        let meant = scene.filter(|_| on_stage || topic.is_empty());
        if let Some(open) = meant {
            let high = scenes.values().copied().fold(1.0, f32::max);
            scenes.insert(open, high * 1.01);
        }
        let scenes = sorted(scenes);
        for (n, s) in &mut library {
            let node = &graph.nodes[*n as usize];
            let chosen = node.chosen && set.links;
            *s *= 1.0 + if node.major { set.major } else { 0.0 } + if chosen { set.chosen } else { 0.0 };
        }
        if set.links {
            let high = library.values().copied().fold(0.0, f32::max).max(0.1);
            let best = scenes.first().map_or(1.0, |s| s.1);
            for &(n, s) in scenes.iter().take(3) {
                // A scene that shares one common word with the question must not speak for it.
                let sure = self.cover(n, &topic).max(if Some(n) == meant { 0.5 } else { 0.0 });
                for (other, ..) in graph.around(n).filter(|l| l.1.relation.is_cited()) {
                    let own = near.as_ref().map_or(0.0, |v| v[other as usize]).max(0.0);
                    *library.entry(other).or_default() += high * set.hub * sure * (s / best) * (0.5 + own);
                }
            }
        }
        let library = sorted(library);

        // The theorem that the scene at hand stands on, the one nearest to the question.
        let high = words.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
        let fit = |n: u32| words[n as usize] / high + near.as_ref().map_or(0.0, |v| v[n as usize]);
        let partner = |scene: u32| {
            let cited = graph.around(scene).filter(|l| set.links && l.1.relation.is_cited()).map(|l| l.0);
            cited.max_by(|a, b| fit(*a).total_cmp(&fit(*b)).then(b.cmp(a)))
        };
        // A question that is the title of a scene wants that scene. One that only contains it asks for more.
        let titled = scenes.first().is_some_and(|&(n, _)| {
            let title = terms.of(&graph.nodes[n as usize].title);
            title.len() > 1 && title.iter().all(|t| topic.contains(t)) && topic.iter().all(|t| title.contains(t))
        });
        merge(library, scenes, intent, titled, partner)
    }
}

/// The question without the words that only say what to look for.
fn topic_text(text: &str, terms: &Terms) -> String {
    let keep = |w: &&str| {
        let t = terms.stem(w);
        !SCENE.contains(&t.as_str()) && !["lean", "theorem", "definit", "declar"].contains(&t.as_str())
    };
    crate::terms::words(text).into_iter().map(|w| w.1).filter(keep).collect::<Vec<_>>().join(" ")
}

/// Scenes are few, so the best one always gets a place, and the theorem behind it stands beside it. A question that asks
/// to see something gets scenes first.
fn merge(
    library: Vec<(u32, f32)>,
    scenes: Vec<(u32, f32)>,
    intent: Intent,
    titled: bool,
    partner: impl Fn(u32) -> Option<u32>,
) -> Vec<(u32, f32)> {
    let (every, at, count) = match intent {
        Intent { scene: true, theorem: false } => (1, 0, 4),
        Intent { scene: true, theorem: true } => (4, 2, 4),
        _ => (6, if titled { 0 } else { 2 }, 2),
    };
    let mut out: Vec<(u32, f32)> = vec![];
    let mut scenes = scenes.into_iter().take(count);
    for (i, item) in library.into_iter().enumerate() {
        if i >= at
            && (i - at) % every == 0
            && let Some(scene) = scenes.next()
        {
            out.push(scene);
            let theorem = if intent.scene && !intent.theorem { None } else { partner(scene.0) };
            out.extend(theorem.map(|t| (t, scene.1)));
        }
        out.push(item);
    }
    out.extend(scenes);
    let mut seen = std::collections::HashSet::new();
    out.retain(|o| seen.insert(o.0));
    out
}

fn sorted(score: HashMap<u32, f32>) -> Vec<(u32, f32)> {
    let mut list: Vec<(u32, f32)> = score.into_iter().collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    list
}

fn top(score: &[f32], k: usize, keep: impl Fn(u32) -> bool) -> Vec<(u32, f32)> {
    let mut list: Vec<(u32, f32)> =
        (0u32..).zip(score).filter(|(n, s)| **s > 0.0 && keep(*n)).map(|(n, s)| (n, *s)).collect();
    let order = |a: &(u32, f32), b: &(u32, f32)| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0));
    if list.len() > k {
        list.select_nth_unstable_by(k, order);
        list.truncate(k);
    }
    list.sort_by(order);
    list
}
