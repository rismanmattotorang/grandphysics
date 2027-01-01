use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "QuantumMechanics.RectangularBarrier";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "tunnelling",
            title: "Quantum tunnelling",
            domain: Domain::Quantum,
            idea: "A quantum particle can appear beyond a wall it does not have the energy to climb.",
            explore: &[
                "Widen the barrier a little. The transmitted part collapses.",
                "Raise the energy above the barrier. Some of the wave still reflects.",
                "Set the barrier height to zero. The packet only spreads.",
            ],
            equation: r"i\,\partial_t\psi = -\tfrac12\psi'' + V(x)\,\psi",
            duration: 10.0,
        },
        vec![
            param("v0", "V₀", "Barrier height", "E₀", [0.0, 3.0, 0.05], 1.2),
            param("width", "w", "Barrier width", "", [0.2, 3.0, 0.1], 0.6),
            param("k", "k₀", "Packet wave number", "", [1.0, 4.0, 0.1], 2.5),
        ],
        vec![
            defines(&format!("{NS}.potentialFunction"), "V₀ between the barrier walls, zero elsewhere."),
            checks(
                &format!("{NS}.potentialOperator_isSelfAdjoint"),
                "A self-adjoint potential lets the evolution keep probability.",
            ),
        ],
    )
}

const L: f64 = 80.0;
const N: usize = 1600;
const DT: f64 = 0.02;
/// Solver steps between stored pictures.
const STRIDE: usize = 10;

type C = [f64; 2];

fn mul(a: C, b: C) -> C {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn div(a: C, b: C) -> C {
    let d = b[0] * b[0] + b[1] * b[1];
    [(a[0] * b[0] + a[1] * b[1]) / d, (a[1] * b[0] - a[0] * b[1]) / d]
}

struct Barrier {
    v0: f64,
    half: f64,
    energy: f64,
    speed: f64,
    snaps: Vec<Vec<f32>>,
    parts: Vec<[f64; 3]>,
    norm_drift: f64,
}

fn x_of(i: usize) -> f64 {
    -L / 2.0 + L * (i + 1) as f64 / (N + 1) as f64
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let k = p["k"];
    let energy = 0.5 * k * k;
    let v0 = p["v0"] * energy;
    let half = p["width"] / 2.0;
    let dx = L / (N + 1) as f64;
    let total = 32.0 / k;
    let steps = (total / DT).ceil() as usize;
    // Crank–Nicolson: (1 + iHΔt/2)ψ' = (1 − iHΔt/2)ψ, unitary for symmetric H.
    let off = -0.5 / (dx * dx);
    let diag: Vec<f64> = (0..N)
        .map(|i| {
            // Fraction of the cell covered by the barrier, so the width slider is smooth.
            let (lo, hi) = (x_of(i) - dx / 2.0, x_of(i) + dx / 2.0);
            1.0 / (dx * dx) + v0 * ((hi.min(half) - lo.max(-half)) / dx).clamp(0.0, 1.0)
        })
        .collect();
    let h = DT / 2.0;
    let mut psi: Vec<C> = (0..N)
        .map(|i| {
            let x = x_of(i) + 14.0;
            let (s, c) = (k * x).sin_cos();
            let g = (-x * x / 16.0).exp();
            [g * c, g * s]
        })
        .collect();
    let mass = |psi: &[C]| psi.iter().map(|z| z[0] * z[0] + z[1] * z[1]).sum::<f64>() * dx;
    let scale = mass(&psi).sqrt().recip();
    psi.iter_mut().for_each(|z| *z = [z[0] * scale, z[1] * scale]);
    // The matrix is constant, so its elimination factors are computed once.
    let b = [0.0, h * off];
    let mut upper = vec![[0.0; 2]; N];
    let mut pivot = vec![[0.0; 2]; N];
    for i in 0..N {
        let mut d = [1.0, h * diag[i]];
        if i > 0 {
            let m = mul(b, upper[i - 1]);
            d = [d[0] - m[0], d[1] - m[1]];
        }
        pivot[i] = d;
        upper[i] = div(b, d);
    }
    let mut out = Barrier { v0, half, energy, speed: total / duration, snaps: vec![], parts: vec![], norm_drift: 0.0 };
    let mut rhs = vec![[0.0; 2]; N];
    for step in 0..=steps {
        if step % STRIDE == 0 {
            let dens: Vec<f32> = psi.iter().map(|z| (z[0] * z[0] + z[1] * z[1]) as f32).collect();
            let mut part = [0.0; 3];
            for (i, z) in psi.iter().enumerate() {
                let x = x_of(i);
                let slot = if x < -half {
                    0
                } else if x <= half {
                    1
                } else {
                    2
                };
                part[slot] += (z[0] * z[0] + z[1] * z[1]) * dx;
            }
            out.norm_drift = out.norm_drift.max((mass(&psi) - 1.0).abs());
            out.parts.push(part);
            out.snaps.push(dens);
        }
        for i in 0..N {
            let side = |j: Option<usize>| j.and_then(|j| psi.get(j)).copied().unwrap_or([0.0; 2]);
            let (l, r) = (side(i.checked_sub(1)), side(Some(i + 1)));
            let hp = [off * (l[0] + r[0]) + diag[i] * psi[i][0], off * (l[1] + r[1]) + diag[i] * psi[i][1]];
            rhs[i] = [psi[i][0] + h * hp[1], psi[i][1] - h * hp[0]];
        }
        for i in 0..N {
            if i > 0 {
                let m = mul(b, psi[i - 1]);
                rhs[i] = [rhs[i][0] - m[0], rhs[i][1] - m[1]];
            }
            psi[i] = div(rhs[i], pivot[i]);
        }
        for i in (0..N - 1).rev() {
            let m = mul(upper[i], psi[i + 1]);
            psi[i] = [psi[i][0] - m[0], psi[i][1] - m[1]];
        }
    }
    Box::new(out)
}

impl Barrier {
    fn slot(&self, t: f64) -> (usize, f64) {
        let u = (t * self.speed / (DT * STRIDE as f64)).clamp(0.0, (self.snaps.len() - 1) as f64);
        let i = (u as usize).min(self.snaps.len().saturating_sub(2));
        (i, u - i as f64)
    }
    fn part(&self, t: f64, side: usize) -> f64 {
        let (i, f) = self.slot(t);
        self.parts[i][side] * (1.0 - f) + self.parts[i + 1][side] * f
    }
}

impl Scene for Barrier {
    fn frame(&self, t: f64) -> Frame {
        let (i, f) = self.slot(t);
        let pts: Vec<_> = (0..N)
            .step_by(3)
            .filter(|&j| x_of(j).abs() < 30.0)
            .map(|j| [x_of(j), f64::from(self.snaps[i][j]) * (1.0 - f) + f64::from(self.snaps[i + 1][j]) * f])
            .collect();
        let top = 0.45;
        let wall = self.v0 / (3.2 * self.energy) * top;
        let level = top / 3.2;
        Frame {
            t,
            panels: vec![graph(
                "Wave packet and barrier",
                [-30.0, 0.0, 30.0, top],
                ["position", "probability density"],
                vec![
                    gp_scene::Prim::Area {
                        pts: vec![[-self.half, 0.0], [-self.half, wall], [self.half, wall], [self.half, 0.0]],
                        ink: Ink::Warm,
                        alpha: 0.55,
                    },
                    dashed(vec![[-30.0, level], [30.0, level]], Ink::Muted, 1.0),
                    label([-25.0, level + 0.018], "packet energy", Ink::Muted),
                    area(pts.clone(), 0.0, Ink::Primary, 0.3),
                    line(pts, Ink::Primary, 2.0),
                ],
            )],
            readouts: vec![
                readout("Reflected side", 100.0 * self.part(t, 0), "%"),
                readout("Inside barrier", 100.0 * self.part(t, 1), "%"),
                readout("Beyond barrier", 100.0 * self.part(t, 2), "%"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pick = |s: usize| {
            self.parts
                .iter()
                .enumerate()
                .map(|(i, p)| [i as f64 * DT * STRIDE as f64 / self.speed, 100.0 * p[s]])
                .collect()
        };
        vec![timeline(
            "Where the probability is",
            "share (%)",
            vec![
                series("Before barrier", Ink::Secondary, pick(0)),
                series("Inside", Ink::Warm, pick(1)),
                series("Beyond", Ink::Primary, pick(2)),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        vec![proved(
            "Total probability stays 1",
            &format!("{NS}.potentialOperator_isSelfAdjoint"),
            self.norm_drift,
            1e-9,
        )]
    }
}
