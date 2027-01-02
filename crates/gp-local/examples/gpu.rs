//! Reads one prompt on the graphics processor and on the processor, and compares the results and the times.
//!
//! ```sh
//! cargo run --release -p gp-local --features gpu --example gpu -- <model.gguf> [tokens]
//! ```
//!
//! `GP_ANY_DEVICE=1` also takes a device that a program only imitates, to check the results without the hardware.

use smiley_core::kv::{KvCache, KvPrec};
use smiley_core::model::{State, StepStats};
use smiley_core::offload::Offloaded;
use smiley_core::pool::Pool;
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("the path of a model file");
    let tokens: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(512);
    let model = smiley_core::model::keep::open(path.as_ref()).map_err(anyhow::Error::msg)?;
    let c = model.cfg;
    let context = tokens + 64;
    let threads = std::thread::available_parallelism()?.get();
    let pool = Pool::new(threads);
    let prompt: Vec<u32> = (0..tokens).map(|i| ((i * 37) % 1000 + 5) as u32).collect();
    #[allow(clippy::type_complexity)]
    let read = |device: Option<Offloaded>| -> anyhow::Result<(Vec<f32>, Vec<f32>, f64, Option<Offloaded>)> {
        let mut state = State::new(&c, 64, 1, context, threads, model.rope_factors.as_deref());
        state.offload = device;
        let mut kv = KvCache::new(KvPrec::F16, c.n_layer, c.n_kv_head, c.head_dim, context);
        let mut stats = StepStats::default();
        let mut go = |state: &mut State, tokens: &[u32], at: usize, want: &[usize]| {
            model.forward(state, &mut kv, &pool, tokens, at, want, &mut stats).map_err(anyhow::Error::msg)
        };
        // One chunk that is not timed: it loads the file and prepares the programs of the device.
        go(&mut state, &prompt[..64.min(tokens)], 0, &[])?;
        let t = Instant::now();
        let mut at = 0;
        for chunk in prompt.chunks(64) {
            let last = [chunk.len() - 1];
            go(&mut state, chunk, at, if at + chunk.len() == tokens { &last } else { &[] })?;
            at += chunk.len();
        }
        let seconds = t.elapsed().as_secs_f64();
        let first = state.logits.clone();
        // The processor goes on from the cache that the device filled.
        go(&mut state, &[42], tokens, &[0])?;
        Ok((first, state.logits.clone(), tokens as f64 / seconds, state.offload.take()))
    };
    let t = Instant::now();
    let any = std::env::var_os("GP_ANY_DEVICE").is_some();
    let device = gp_local::gpu::Gpu::open(&model, context, any)?;
    println!("weights on the device after {:.1} s", t.elapsed().as_secs_f64());
    let (first, second, gpu, device) = read(Some(Offloaded::new(Box::new(device), false)))?;
    let device = device.expect("it was given");
    println!("{}: {gpu:.1} tokens/s, {} tokens read, failed: {:?}", device.name(), device.rows, device.failed);
    let (first_cpu, second_cpu, cpu, _) = read(None)?;
    println!("processor, {threads} threads, {}: {cpu:.1} tokens/s", smiley_core::simd_name());
    for (what, a, b) in [("end of the prompt", first, first_cpu), ("next token", second, second_cpu)] {
        println!("{what}: {}", compare(&a, &b));
    }
    Ok(())
}

/// How far two distributions over the vocabulary are apart.
fn compare(a: &[f32], b: &[f32]) -> String {
    let soft = |v: &[f32]| {
        let most = v.iter().copied().fold(f32::MIN, f32::max);
        let e: Vec<f64> = v.iter().map(|x| f64::from(x - most).exp()).collect();
        let sum: f64 = e.iter().sum();
        e.iter().map(|x| x / sum).collect::<Vec<_>>()
    };
    let top = |v: &[f32]| (0..v.len()).max_by(|&i, &j| v[i].total_cmp(&v[j])).unwrap_or(0);
    let (p, q) = (soft(a), soft(b));
    let kl: f64 = p.iter().zip(&q).filter(|(p, _)| **p > 0.0).map(|(p, q)| p * (p / q.max(1e-300)).ln()).sum();
    format!("most likely token {} and {}, divergence {kl:.2e}", top(a), top(b))
}
