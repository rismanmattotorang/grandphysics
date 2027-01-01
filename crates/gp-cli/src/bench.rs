use anyhow::Result;
use gp_compute::{Gravity, Planner, disc};
use serde_json::json;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn time_ms(mut f: impl FnMut()) -> f64 {
    let start = Instant::now();
    f();
    start.elapsed().as_secs_f64() * 1e3
}

pub fn run(root: &Path, as_json: bool) -> Result<()> {
    let mut scenes = vec![];
    for spec in gp_sim::catalog() {
        let open =
            median((0..5).map(|_| time_ms(|| drop(black_box(gp_sim::open(&spec.id, &spec.defaults()))))).collect());
        let (_, s) = gp_sim::open(&spec.id, &spec.defaults()).expect("catalog ids open");
        let mut frames: Vec<f64> =
            (0..240).map(|k| time_ms(|| drop(black_box(s.frame(spec.duration * f64::from(k) / 240.0))))).collect();
        frames.sort_by(f64::total_cmp);
        scenes
            .push(json!({"scene": spec.id, "open_ms": open, "frame_p50_ms": frames[120], "frame_p99_ms": frames[237]}));
    }

    let mut index = json!(null);
    if let Some(dir) = gp_repos::locate(root, "physlib") {
        gp_lean::index_tree(&dir, "physlib", "", None)?;
        let cold = median(
            (0..3).map(|_| time_ms(|| drop(black_box(gp_lean::index_tree(&dir, "physlib", "", None))))).collect(),
        );
        let (ix, _) = gp_lean::index_tree(&dir, "physlib", "", None)?;
        let warm = median(
            (0..3).map(|_| time_ms(|| drop(black_box(gp_lean::index_tree(&dir, "physlib", "", Some(&ix)))))).collect(),
        );
        index = json!({"full_ms": cold, "unchanged_ms": warm, "stats": ix.stats()});
    }

    let planner = Planner::detect();
    let law = Gravity { g: 1.0, softening: 0.05, dt: 0.01 };
    let sizes = [256usize, 1024, 4096, 8192];
    let mut devices = vec![];
    for (b, cost) in planner.devices() {
        let mut ms = vec![];
        for n in sizes {
            let pos = disc(n).pos;
            b.accelerations(&pos, &law)?;
            ms.push(median((0..3).map(|_| time_ms(|| drop(black_box(b.accelerations(&pos, &law))))).collect()));
        }
        devices.push(json!({"device": b.name(), "setup_us": cost.setup * 1e6, "ps_per_pair": cost.per_pair * 1e12, "bodies": sizes, "ms": ms}));
    }
    let choices: Vec<_> = sizes.iter().map(|&n| json!({"bodies": n, "device": planner.choose(n).name()})).collect();
    let report = json!({"scenes": scenes, "index": index, "devices": devices, "planner": choices});

    if as_json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    println!("{:<24}{:>10}{:>14}{:>14}", "scene", "open ms", "frame p50 ms", "frame p99 ms");
    for s in &scenes {
        let f = |k: &str| s[k].as_f64().unwrap_or(f64::NAN);
        println!(
            "{:<24}{:>10.2}{:>14.3}{:>14.3}",
            s["scene"].as_str().unwrap_or(""),
            f("open_ms"),
            f("frame_p50_ms"),
            f("frame_p99_ms")
        );
    }
    println!(
        "\nindex {index}\n\n{:<40}{:>8}{:>8}{:>8}{:>8}  bodies, ms per evaluation",
        "device", sizes[0], sizes[1], sizes[2], sizes[3]
    );
    for d in &devices {
        print!("{:<40}", d["device"].as_str().unwrap_or(""));
        for v in d["ms"].as_array().into_iter().flatten() {
            print!("{:>8.2}", v.as_f64().unwrap_or(f64::NAN));
        }
        println!();
    }
    Ok(())
}
