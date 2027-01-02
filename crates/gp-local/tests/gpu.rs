//! Reads prompts with and without a graphics processor. It needs a model:
//! `GP_TEST_MODEL=model.gguf cargo test --release -p gp-local --features gpu --test gpu`
//!
//! Without the hardware, a program that imitates a device (`lavapipe`) is enough.
#![cfg(feature = "gpu")]

use smiley_core::kv::{KvCache, KvPrec};
use smiley_core::model::{State, StepStats, keep};
use smiley_core::offload::{Offload, Offloaded};
use smiley_core::pool::Pool;

/// A device that is lost in the middle of a prompt.
struct Lost(gp_local::gpu::Gpu);
impl Offload for Lost {
    fn name(&self) -> &str {
        self.0.name()
    }
    fn max_rows(&self) -> usize {
        self.0.max_rows()
    }
    fn run(&mut self, kv: &mut KvCache, x: &mut [f32], start: usize) -> Result<(), String> {
        if start >= 64 { Err("the device was lost".into()) } else { self.0.run(kv, x, start) }
    }
}

#[test]
fn a_device_reads_what_the_processor_reads() {
    let Some(path) = std::env::var_os("GP_TEST_MODEL") else {
        return eprintln!("skipped: set GP_TEST_MODEL to a model file");
    };
    let model = keep::open(path.as_ref()).unwrap();
    let c = model.cfg;
    let prompt = model.tk.encode(&"The period of a pendulum grows with the square root of its length. ".repeat(12));
    let context = prompt.len() + 8;
    let open = || gp_local::gpu::Gpu::open(&model, context, true);
    let device = match open() {
        Ok(d) => d,
        Err(e) => return eprintln!("skipped: {e:#}"),
    };
    let pool = Pool::new(4);
    let read = |device: Option<Box<dyn Offload>>| {
        let mut state = State::new(&c, 64, 1, context, 4, model.rope_factors.as_deref());
        state.offload = device.map(|d| Offloaded::new(d, false));
        let mut kv = KvCache::new(KvPrec::F16, c.n_layer, c.n_kv_head, c.head_dim, context);
        let mut at = 0;
        for chunk in prompt.chunks(64) {
            model
                .forward(&mut state, &mut kv, &pool, chunk, at, &[chunk.len() - 1], &mut StepStats::default())
                .unwrap();
            at += chunk.len();
        }
        assert_eq!(kv.filled(), prompt.len());
        let off = state.offload.take();
        let first: Vec<f32> = [true, false]
            .iter()
            .flat_map(|&k| (0..c.n_kv_head).flat_map(move |h| [(k, h)]))
            .flat_map(|(k, h)| kv.stored(k, 0, h, 0, prompt.len()).chunks(2).map(half).collect::<Vec<_>>())
            .collect();
        (state.logits, off.map(|o| (o.rows, o.failed)), first)
    };
    let (here, _, first_here) = read(None);
    let (there, used, first_there) = read(Some(Box::new(device)));
    let (rows, failed) = used.unwrap();
    assert!(failed.is_none() && rows >= 128, "{rows} tokens, {failed:?}");
    // The first layer has nothing to add up from before, so it has to be the same but for the rounding of its numbers.
    let size = first_here.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
    let gap = first_here.iter().zip(&first_there).map(|(a, b)| f64::from(a - b).powi(2)).sum::<f64>();
    println!("first layer: {:.1e} apart", (gap / size).sqrt());
    assert!((gap / size).sqrt() < 1e-4);
    let (partly, used, _) = read(Some(Box::new(Lost(open().unwrap()))));
    assert_eq!(used.unwrap(), (64, Some("the device was lost".into())));
    for (what, other) in [("on the device", there), ("with a device that was lost", partly)] {
        let d = divergence(&here, &other);
        println!("{what}: divergence {d:.1e}");
        // Later layers round to 8 bits what the earlier ones left, so tiny gaps grow. Changing each input by one part in
        // a million moves the processor's own result by 0.006 on one prompt, and prompts differ by some factor.
        assert!(d < 0.1, "{what}: {d}");
    }
}

fn half(b: &[u8]) -> f32 {
    smiley_core::gguf::f16(u16::from_le_bytes([b[0], b[1]]))
}

fn divergence(a: &[f32], b: &[f32]) -> f64 {
    let soft = |v: &[f32]| {
        let most = v.iter().copied().fold(f32::MIN, f32::max);
        let e: Vec<f64> = v.iter().map(|x| f64::from(x - most).exp()).collect();
        let sum: f64 = e.iter().sum();
        e.iter().map(|x| x / sum).collect::<Vec<_>>()
    };
    soft(a).iter().zip(soft(b)).filter(|(p, _)| **p > 0.0).map(|(p, q)| p * (p / q.max(1e-300)).ln()).sum()
}
