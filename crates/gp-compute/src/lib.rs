//! One physics kernel, many devices.
//!
//! [`Backend`] is the seam for every accelerator. CPU backends are always
//! present, `wgpu` covers GPUs behind the `gpu` feature, and a TPU, NPU or
//! other XPU joins by implementing the same trait and calling
//! [`Planner::register`]. The planner does not guess: it times each backend
//! and fits `time(n) = setup + per_pair · n²`, then picks the cheapest.

mod cpu;
#[cfg(feature = "gpu")]
mod gpu;

pub use cpu::{Parallel, Serial};
#[cfg(feature = "gpu")]
pub use gpu::Gpu;

use anyhow::Result;
use serde::Serialize;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Cpu,
    Gpu,
    Tpu,
    Npu,
    /// Any other accelerator.
    Xpu,
}

/// Bodies as `[x, y, z, mass]`, the layout GPUs want.
#[derive(Clone, Debug, PartialEq)]
pub struct Bodies {
    pub pos: Vec<[f32; 4]>,
    pub vel: Vec<[f32; 4]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Gravity {
    pub g: f32,
    /// Plummer softening length, which keeps close encounters finite.
    pub softening: f32,
    pub dt: f32,
}

pub trait Backend: Send + Sync {
    fn name(&self) -> String;
    fn kind(&self) -> DeviceKind;
    /// Accelerations from all pairs, `O(n²)`.
    fn accelerations(&self, pos: &[[f32; 4]], law: &Gravity) -> Result<Vec<[f32; 4]>>;
}

/// Leapfrog steps with forces from `backend`.
pub fn advance(backend: &dyn Backend, b: &mut Bodies, law: &Gravity, steps: usize) -> Result<()> {
    let kick = |v: &mut [[f32; 4]], a: &[[f32; 4]]| {
        for (v, a) in v.iter_mut().zip(a) {
            for k in 0..3 {
                v[k] += 0.5 * law.dt * a[k];
            }
        }
    };
    let mut acc = backend.accelerations(&b.pos, law)?;
    for _ in 0..steps {
        kick(&mut b.vel, &acc);
        for (p, v) in b.pos.iter_mut().zip(&b.vel) {
            for k in 0..3 {
                p[k] += law.dt * v[k];
            }
        }
        acc = backend.accelerations(&b.pos, law)?;
        kick(&mut b.vel, &acc);
    }
    Ok(())
}

/// Fitted cost `setup + per_pair · n²`, in seconds.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Cost {
    pub setup: f64,
    pub per_pair: f64,
}

impl Cost {
    pub fn at(&self, n: usize) -> f64 {
        self.setup + self.per_pair * (n as f64).powi(2)
    }

    /// Exact solution of the two-point system, with negatives clipped to zero.
    pub fn fit((n1, t1): (usize, f64), (n2, t2): (usize, f64)) -> Self {
        let (p1, p2) = ((n1 as f64).powi(2), (n2 as f64).powi(2));
        let per_pair = ((t2 - t1) / (p2 - p1)).max(0.0);
        Cost { setup: (t1 - per_pair * p1).max(0.0), per_pair }
    }
}

struct Entry {
    backend: Box<dyn Backend>,
    cost: Cost,
}

pub struct Planner {
    entries: Vec<Entry>,
}

impl Planner {
    /// All backends that work on this machine, calibrated.
    pub fn detect() -> Self {
        let mut p = Planner { entries: vec![] };
        // The CPU backends cannot fail.
        let _ = p.register(Box::new(Serial));
        let _ = p.register(Box::new(Parallel));
        #[cfg(feature = "gpu")]
        if let Ok(gpu) = Gpu::new() {
            let _ = p.register(Box::new(gpu));
        }
        p
    }

    /// Calibrates and adds a backend. One that errors is not added.
    pub fn register(&mut self, backend: Box<dyn Backend>) -> Result<Cost> {
        let law = Gravity { g: 1.0, softening: 0.05, dt: 0.01 };
        let time = |n: usize| -> Result<(usize, f64)> {
            let pos = disc(n).pos;
            backend.accelerations(&pos, &law)?;
            let mut best = f64::INFINITY;
            for _ in 0..3 {
                let start = Instant::now();
                backend.accelerations(&pos, &law)?;
                best = best.min(start.elapsed().as_secs_f64());
            }
            Ok((n, best))
        };
        let cost = Cost::fit(time(128)?, time(1536)?);
        self.entries.push(Entry { backend, cost });
        Ok(cost)
    }

    pub fn choose(&self, n: usize) -> &dyn Backend {
        let best = self.entries.iter().min_by(|a, b| a.cost.at(n).total_cmp(&b.cost.at(n)));
        best.map_or(&Serial, |e| e.backend.as_ref())
    }

    pub fn devices(&self) -> impl Iterator<Item = (&dyn Backend, Cost)> {
        self.entries.iter().map(|e| (e.backend.as_ref(), e.cost))
    }
}

/// A rotating disc, the standard benchmark input. Deterministic.
pub fn disc(n: usize) -> Bodies {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    let mut b = Bodies { pos: Vec::with_capacity(n), vel: Vec::with_capacity(n) };
    for i in 0..n {
        let r = ((i as f32 + 0.5) / n as f32).sqrt();
        let (s, c) = (golden * i as f32).sin_cos();
        b.pos.push([r * c, r * s, 0.02 * (i as f32 * 12.9898).sin(), 1.0 / n as f32]);
        // Circular speed for the mass enclosed by a uniform disc.
        b.vel.push([-s * r.sqrt(), c * r.sqrt(), 0.0, 0.0]);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAW: Gravity = Gravity { g: 1.0, softening: 0.05, dt: 0.002 };

    fn max_gap(a: &[[f32; 4]], b: &[[f32; 4]]) -> f32 {
        a.iter().flatten().zip(b.iter().flatten()).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn two_bodies_attract_by_newtons_law() {
        let law = Gravity { softening: 0.0, ..LAW };
        let a = Serial.accelerations(&[[0.0, 0.0, 0.0, 3.0], [2.0, 0.0, 0.0, 5.0]], &law).unwrap();
        assert!((a[0][0] - 5.0 / 4.0).abs() < 1e-6 && (a[1][0] + 3.0 / 4.0).abs() < 1e-6);
    }

    #[test]
    fn backends_agree() {
        let pos = disc(777).pos;
        let reference = Serial.accelerations(&pos, &LAW).unwrap();
        for (b, _) in Planner::detect().devices() {
            let gap = max_gap(&reference, &b.accelerations(&pos, &LAW).unwrap());
            assert!(gap < 2e-4, "{} differs by {gap}", b.name());
        }
    }

    #[test]
    fn momentum_is_conserved() {
        let mut b = disc(300);
        let p = |b: &Bodies| -> [f32; 2] {
            std::array::from_fn(|k| b.pos.iter().zip(&b.vel).map(|(p, v)| p[3] * v[k]).sum())
        };
        let before = p(&b);
        advance(&Parallel, &mut b, &LAW, 50).unwrap();
        let after = p(&b);
        assert!((before[0] - after[0]).hypot(before[1] - after[1]) < 1e-5);
    }

    #[test]
    fn planner_switches_at_the_crossover() {
        struct Fake(&'static str);
        impl Backend for Fake {
            fn name(&self) -> String {
                self.0.into()
            }
            fn kind(&self) -> DeviceKind {
                DeviceKind::Xpu
            }
            fn accelerations(&self, pos: &[[f32; 4]], _: &Gravity) -> Result<Vec<[f32; 4]>> {
                Ok(vec![[0.0; 4]; pos.len()])
            }
        }
        // Costs cross at n² = (10 − 0) / (0.1 − 0) = 100, so n = 10.
        let entry =
            |name, setup, per_pair| Entry { backend: Box::new(Fake(name)) as _, cost: Cost { setup, per_pair } };
        let p = Planner { entries: vec![entry("near", 0.0, 0.1), entry("far", 10.0, 0.0)] };
        assert_eq!((p.choose(9).name(), p.choose(11).name()), ("near".into(), "far".into()));
    }
}
