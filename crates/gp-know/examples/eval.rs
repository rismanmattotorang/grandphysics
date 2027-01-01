//! Scores search on `eval/questions.json`: `cargo run --release -p gp-know --example eval -- [dev|test|all] [-v]`.

use gp_know::{Knowledge, Library, Query, Settings};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

#[derive(Deserialize)]
struct Question {
    id: String,
    kind: String,
    split: String,
    question: String,
    gold: Vec<String>,
}

/// What the project had before: every word must occur in the name or the comment. Scenes were not searched.
fn before(library: &Library, text: &str) -> Vec<String> {
    library.repos().flat_map(|(_, ix)| ix.search(text, 10)).take(10).map(|(_, d)| format!("decl:{}", d.name)).collect()
}

/// The same after the question words are dropped, as a careful agent would send it.
fn before_keywords(library: &Library, text: &str) -> Vec<String> {
    const SMALL: &str = " a an the of in on at to is are was do does how why what which when where who if it its that this \
        for from with without into and or not can must i my me you we be by as show simulate scene simulation animation ";
    let words: Vec<&str> =
        text.split_whitespace().filter(|w| !SMALL.contains(&format!(" {} ", w.to_lowercase()))).collect();
    before(library, &words.join(" "))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let split = args.first().map_or("dev", |s| s.as_str());
    let verbose = args.iter().any(|a| a == "-v");
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/eval/questions.json");
    let all: Vec<Question> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let set: Vec<&Question> = all.iter().filter(|q| split == "all" || q.split == split).collect();
    let library = Arc::new(Library::load(&[std::env::current_dir().unwrap()]));
    let t = Instant::now();
    let k = Knowledge::new(library.clone());
    println!(
        "built in {:.2?}: {} nodes, {} links; {} questions ({split})",
        t.elapsed(),
        k.graph().nodes.len(),
        k.graph().edges.len(),
        set.len()
    );

    if split == "dump" {
        // The texts behind the vectors, to measure other encoders outside this program.
        for n in &k.graph().nodes {
            println!("{}", serde_json::json!([n.id, n.minor, n.title, n.text, n.place]));
        }
        return;
    }
    let d = Settings::default();
    let find = |s: Settings| {
        move |k: &Knowledge, text: &str| -> Vec<String> {
            let q = Query { text, scene: None, limit: 10, max_chars: 1_000_000 };
            k.search_with(&q, &s).into_iter().map(|p| p.id).collect()
        }
    };
    type Run<'a> = Box<dyn Fn(&Knowledge, &str) -> Vec<String> + 'a>;
    let mut runs: Vec<(String, Run)> = vec![
        ("search before".into(), Box::new(|k, t| before(k.library(), t))),
        ("search before, key words".into(), Box::new(|k, t| before_keywords(k.library(), t))),
        ("words".into(), Box::new(find(Settings { meaning: 0.0, links: false, ..d }))),
        ("words + links".into(), Box::new(find(Settings { meaning: 0.0, ..d }))),
        ("words + meaning".into(), Box::new(find(Settings { links: false, ..d }))),
        ("words + meaning + links".into(), Box::new(find(d))),
    ];
    // Other settings as name=value, to try on the dev half.
    for a in args.iter().filter(|a| a.contains('=') && !a.starts_with('-')) {
        let mut s = d;
        for part in a.split(',') {
            let (key, v) = part.split_once('=').unwrap();
            let v: f32 = v.parse().unwrap();
            match key {
                "meaning" => s.meaning = v,
                "links" => s.links = v > 0.0,
                "k1" => s.k1 = v,
                "b" => s.b = v,
                "name" => s.fields[0] = v,
                "text" => s.fields[1] = v,
                "detail" => s.fields[2] = v,
                "place" => s.fields[3] = v,
                "major" => s.major = v,
                "chosen" => s.chosen = v,
                "hub" => s.hub = v,
                _ => panic!("no setting {key}"),
            }
        }
        runs.push((a.clone(), Box::new(find(s))));
    }
    let kinds: Vec<&str> = ["term", "plain", "random", "scene", "link"].to_vec();
    println!("{:<28} {:>5} {:>5} {:>5} {:>7}  MRR by kind: {}", "", "hit1", "hit5", "MRR", "ms", kinds.join(" "));
    let mut last = 0.0;
    for (name, run) in &runs {
        let (mut one, mut five, mut mrr) = (0, 0, 0.0);
        let mut by: BTreeMap<&str, (f32, usize)> = BTreeMap::new();
        let mut times = vec![];
        for q in &set {
            let t = Instant::now();
            let got = run(&k, &q.question);
            times.push(t.elapsed().as_secs_f64() * 1e3);
            let rank = got.iter().position(|g| q.gold.contains(g));
            one += usize::from(rank == Some(0));
            five += usize::from(rank.is_some_and(|r| r < 5));
            let r = rank.map_or(0.0, |r| 1.0 / (r + 1) as f32);
            mrr += r;
            let e = by.entry(&q.kind).or_default();
            *e = (e.0 + r, e.1 + 1);
            if verbose && rank.is_none_or(|r| r > 2) && name == "words + meaning + links" {
                println!("  {} {:?} rank {rank:?}\n     got {:?}", q.id, q.question, &got[..got.len().min(4)]);
            }
        }
        times.sort_by(f64::total_cmp);
        let n = set.len() as f32;
        if name == "words + meaning + links" {
            last = five as f32 / n;
        }
        let each: Vec<String> =
            kinds.iter().map(|k| by.get(k).map_or("-".into(), |b| format!("{:.2}", b.0 / b.1 as f32))).collect();
        println!(
            "{name:<28} {:>5.2} {:>5.2} {:>5.2} {:>7.2}  {}",
            one as f32 / n,
            five as f32 / n,
            mrr / n,
            times[times.len() / 2],
            each.join("  ")
        );
    }
    // What a model with a small context gets to read.
    for max_chars in [1000, 2000, 4000] {
        let given = |q: &&&Question| {
            let found = k.search(&Query { text: &q.question, scene: None, limit: 8, max_chars });
            found.iter().any(|p| q.gold.contains(&p.id))
        };
        let n = set.iter().filter(given).count();
        println!("in {max_chars} characters, an expected source is there for {n} of {} questions", set.len());
    }
    // For automatic runs: fail when search got clearly worse.
    if let Some(floor) = args.iter().find_map(|a| a.strip_prefix("--floor=")) {
        assert!(last >= floor.parse().unwrap(), "only {last:.2} of the answers are in the first five");
    }
}
