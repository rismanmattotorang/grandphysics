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
        (state.logits, off.map(|o| (o.rows, o.failed)))
    };
    let (here, _) = read(None);
    let (there, used) = read(Some(Box::new(device)));
    let (rows, failed) = used.unwrap();
    assert!(failed.is_none() && rows >= 128, "{rows} tokens, {failed:?}");
    let (half, used) = read(Some(Box::new(Lost(open().unwrap()))));
    assert_eq!(used.unwrap(), (64, Some("the device was lost".into())));
    for (what, other) in [("on the device", there), ("with a device that was lost", half)] {
        let d = divergence(&here, &other);
        println!("{what}: divergence {d:.1e}");
        // Changing each input by one part in a million, which a rounding does, moves the processor's own result by
        // about 0.006: the arithmetic has 8 bits.
        assert!(d < 0.02, "{what}: {d}");
    }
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
