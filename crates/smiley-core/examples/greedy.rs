//! Writes the most likely continuation of a prompt, token by token, with the log-probability of each token.
//! For a comparison with another engine: `greedy <model.gguf> <tokens> <prompt>`.

use smiley_core::kv::{KvCache, KvPrec};
use smiley_core::model::{Model, State, StepStats};
use smiley_core::pool::Pool;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let [_, path, count, prompt] = &a[..] else {
        return Err("usage: greedy <model.gguf> <tokens> <prompt>".into());
    };
    let count: usize = count.parse().map_err(|e| format!("{e}"))?;
    let m = Model::load(smiley_core::gguf::Gguf::open(path.as_ref())?)?;
    let c = m.cfg;
    let mut ids = m.tk.encode(&prompt.replace("\\n", "\n"));
    let ctx = ids.len() + count;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let pool = Pool::new(threads);
    let mut kv = KvCache::new(KvPrec::F16, c.n_layer, c.n_kv_head, c.head_dim, ctx);
    let mut st = State::new(&c, 64, 1, ctx, threads, m.rope_factors.as_deref());
    let mut stats = StepStats::default();
    println!("prompt {ids:?}");
    let mut at = 0;
    for _ in 0..count {
        while at < ids.len() {
            let n = (ids.len() - at).min(64);
            let want: &[usize] = if at + n == ids.len() { &[n - 1] } else { &[] };
            m.forward(
                &mut st,
                &mut kv,
                &pool,
                &ids[at..at + n],
                at,
                want,
                &mut stats,
            )?;
            at += n;
        }
        let l = st.logits_row(0, c.n_vocab);
        let (best, top) =
            l.iter()
                .enumerate()
                .fold((0, f32::MIN), |b, (i, &v)| if v > b.1 { (i, v) } else { b });
        let sum: f64 = l.iter().map(|v| ((v - top) as f64).exp()).sum();
        println!("{best} {:.4} {:?}", -sum.ln(), m.tk.piece(best as u32));
        ids.push(best as u32);
    }
    Ok(())
}
