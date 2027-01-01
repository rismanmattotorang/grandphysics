use crate::{Backend, DeviceKind, Gravity};
use anyhow::Result;
use rayon::prelude::*;

/// One core. The reference every other backend is tested against.
pub struct Serial;

/// All cores through Rayon.
pub struct Parallel;

fn pull(p: &[f32; 4], all: &[[f32; 4]], law: &Gravity) -> [f32; 4] {
    let mut a = [0.0f32; 4];
    let eps = law.softening * law.softening;
    for q in all {
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + eps;
        // The body itself contributes zero distance and is skipped this way.
        if r2 > 0.0 {
            let s = law.g * q[3] / (r2 * r2.sqrt());
            a[0] += s * d[0];
            a[1] += s * d[1];
            a[2] += s * d[2];
        }
    }
    a
}

impl Backend for Serial {
    fn name(&self) -> String {
        "CPU, one core".into()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Cpu
    }
    fn accelerations(&self, pos: &[[f32; 4]], law: &Gravity) -> Result<Vec<[f32; 4]>> {
        Ok(pos.iter().map(|p| pull(p, pos, law)).collect())
    }
}

impl Backend for Parallel {
    fn name(&self) -> String {
        format!("CPU, {} threads", rayon::current_num_threads())
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Cpu
    }
    fn accelerations(&self, pos: &[[f32; 4]], law: &Gravity) -> Result<Vec<[f32; 4]>> {
        Ok(pos.par_iter().with_min_len(16).map(|p| pull(p, pos, law)).collect())
    }
}
