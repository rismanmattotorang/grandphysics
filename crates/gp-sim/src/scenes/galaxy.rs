use crate::{Scene, sketch::*};
use gp_compute::{Backend, Bodies, Gravity, advance};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Prim, SceneSpec};

const NS: &str = "ClassicalMechanics.PointParticle.NewtonianSystem";
const DT: f32 = 0.02;
const KEEP: usize = 2;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "galaxy",
            title: "Colliding galaxies",
            domain: Domain::Mechanics,
            idea: "Nothing here but pairs of bodies pulling on each other, and long tails appear.",
            explore: &[
                "Let them pass at a distance. Tides pull out a bridge and two tails.",
                "Aim straight. The cores merge and throw stars far out.",
                "Make the second galaxy light. It is torn apart while the first one hardly notices.",
            ],
            equation: r"\ddot{\mathbf r}_i = G\sum_{j\ne i} m_j\frac{\mathbf r_j-\mathbf r_i}{|\mathbf r_j-\mathbf r_i|^3}",
            duration: 24.0,
        },
        vec![
            param("n", "N", "Bodies", "", [60.0, 400.0, 20.0], 240.0),
            param("miss", "b", "Aim past the centre", "", [0.0, 3.0, 0.1], 1.4),
            param("ratio", "m₂/m₁", "Mass of the second", "", [0.1, 1.0, 0.05], 0.6),
        ],
        vec![
            defines(NS, "Bodies with masses, positions and the forces between them."),
            checks(
                &format!("{NS}.hasDerivAt_momentum"),
                "Only outside forces change the total momentum. There are none.",
            ),
            checks(&format!("{NS}.hasDerivAt_virial"), "The virial changes at the rate 2K + forces · positions."),
        ],
    )
}

struct Galaxy {
    first: usize,
    law: Gravity,
    /// Every second step.
    past: Vec<Bodies>,
    duration: f64,
}

/// A heavy core with light stars on circular orbits.
fn disc_of(stars: usize, mass: f32, at: [f32; 2], v: [f32; 2], law: &Gravity, rng: &mut Rng, out: &mut Bodies) {
    let core = 0.9 * mass;
    out.pos.push([at[0], at[1], 0.0, core]);
    out.vel.push([v[0], v[1], 0.0, 0.0]);
    for _ in 0..stars {
        let r = 0.35 + 1.15 * (rng.unit() as f32).sqrt();
        let (s, c) = (std::f32::consts::TAU * rng.unit() as f32).sin_cos();
        let inner = core + 0.1 * mass * ((r * r - 0.12) / 2.1).clamp(0.0, 1.0);
        let soft = (r * r + law.softening * law.softening).powf(1.5);
        let w = (law.g * inner * r * r / soft).sqrt();
        out.pos.push([at[0] + r * c, at[1] + r * s, 0.05 * (rng.unit() as f32 - 0.5), 0.1 * mass / stars as f32]);
        out.vel.push([v[0] - w * s, v[1] + w * c, 0.0, 0.0]);
    }
}

fn backend() -> Box<dyn Backend> {
    #[cfg(target_arch = "wasm32")]
    return Box::new(gp_compute::Serial);
    #[cfg(not(target_arch = "wasm32"))]
    Box::new(gp_compute::Parallel)
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let law = Gravity { g: 1.0, softening: 0.12, dt: DT };
    let n = p["n"] as usize;
    let (m1, m2, miss) = (1.0f32, p["ratio"] as f32, p["miss"] as f32);
    let total = m1 + m2;
    let first = ((n as f32 * m1 / total) as usize).clamp(20, n - 20);
    let mut b = Bodies { pos: vec![], vel: vec![] };
    let mut rng = Rng(5);
    let (dx, speed) = (4.2f32, 0.75f32);
    disc_of(first - 1, m1, [-dx * m2 / total, -miss * m2 / total], [speed * m2 / total, 0.0], &law, &mut rng, &mut b);
    let other = n - first - 1;
    disc_of(other, m2, [dx * m1 / total, miss * m1 / total], [-speed * m1 / total, 0.0], &law, &mut rng, &mut b);
    let device = backend();
    let steps = (duration as f32 / DT) as usize / KEEP;
    let mut past = Vec::with_capacity(steps + 1);
    past.push(Bodies { pos: b.pos.clone(), vel: b.vel.clone() });
    for _ in 0..steps {
        // The CPU backends cannot fail.
        if advance(device.as_ref(), &mut b, &law, KEEP).is_err() {
            break;
        }
        past.push(Bodies { pos: b.pos.clone(), vel: b.vel.clone() });
    }
    Box::new(Galaxy { first, law, past, duration })
}

fn wide(v: &[f32; 4]) -> [f64; 4] {
    v.map(f64::from)
}

impl Galaxy {
    fn index(&self, t: f64) -> usize {
        ((t / self.duration * (self.past.len() - 1) as f64) as usize).min(self.past.len() - 1)
    }

    /// `(kinetic, potential, forces · positions, virial, momentum)`
    fn sums(&self, b: &Bodies) -> (f64, f64, f64, f64, [f64; 2]) {
        let eps = f64::from(self.law.softening).powi(2);
        let (mut k, mut u, mut w, mut vir, mut p) = (0.0, 0.0, 0.0, 0.0, [0.0; 2]);
        for (i, (x, v)) in b.pos.iter().zip(&b.vel).enumerate() {
            let (x, v) = (wide(x), wide(v));
            let m = x[3];
            k += 0.5 * m * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
            vir += m * (x[0] * v[0] + x[1] * v[1] + x[2] * v[2]);
            p = [p[0] + m * v[0], p[1] + m * v[1]];
            for y in &b.pos[..i] {
                let y = wide(y);
                let r2 = (0..3).map(|a| (x[a] - y[a]).powi(2)).sum::<f64>();
                let s = r2 + eps;
                u -= m * y[3] / s.sqrt();
                w -= m * y[3] * r2 / (s * s.sqrt());
            }
        }
        (k, u, w, vir, p)
    }
}

impl Scene for Galaxy {
    fn frame(&self, t: f64) -> Frame {
        let b = &self.past[self.index(t)];
        let at =
            |r: std::ops::Range<usize>| b.pos[r].iter().map(|p| [f64::from(p[0]), f64::from(p[1])]).collect::<Vec<_>>();
        let (a, c) = (at(0..1)[0], at(self.first..self.first + 1)[0]);
        let trail = |i: usize| {
            self.past[..=self.index(t)]
                .iter()
                .step_by(4)
                .map(|b| [f64::from(b.pos[i][0]), f64::from(b.pos[i][1])])
                .collect()
        };
        let prims = vec![
            line(trail(0), Ink::Faint, 1.5),
            line(trail(self.first), Ink::Faint, 1.5),
            Prim::Dots { pts: at(1..self.first), r: 1.9, ink: Ink::Primary },
            Prim::Dots { pts: at(self.first + 1..b.pos.len()), r: 1.9, ink: Ink::Secondary },
            disc(a, 7.0, Ink::Primary),
            disc(c, 6.0, Ink::Secondary),
        ];
        let (k, u, ..) = self.sums(b);
        Frame {
            t,
            panels: vec![stage("Two galaxies seen from above", [-4.6, -3.0, 4.6, 3.0], prims)],
            readouts: vec![
                readout("Distance between the cores", (a[0] - c[0]).hypot(a[1] - c[1]), ""),
                readout("Kinetic energy", k, ""),
                readout("Potential energy", u, ""),
                readout("Total energy", k + u, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let every = (self.past.len() / 120).max(1);
        let log: Vec<_> = self.past.iter().enumerate().step_by(every).map(|(i, b)| (i, self.sums(b))).collect();
        let time = |i: usize| self.duration * i as f64 / (self.past.len() - 1) as f64;
        let pts = |f: &dyn Fn(f64, f64) -> f64| log.iter().map(|(i, s)| [time(*i), f(s.0, s.1)]).collect();
        vec![timeline(
            "Energy",
            "energy",
            vec![
                series("Kinetic", Ink::Secondary, pts(&|k, _| k)),
                series("Potential", Ink::Warm, pts(&|_, u| u)),
                series("Total", Ink::Primary, pts(&|k, u| k + u)),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let (k0, u0, .., p0) = self.sums(&self.past[0]);
        let scale = k0 + u0.abs();
        let span = f64::from(self.law.dt) * 2.0 * KEEP as f64;
        let (mut push, mut virial, mut energy) = (0.0f64, 0.0f64, 0.0f64);
        for i in (1..self.past.len() - 1).step_by((self.past.len() / 25).max(1)) {
            let (k, u, w, _, p) = self.sums(&self.past[i]);
            push = push.max((p[0] - p0[0]).hypot(p[1] - p0[1]));
            energy = energy.max((k + u - k0 - u0).abs() / scale);
            let rate = (self.sums(&self.past[i + 1]).3 - self.sums(&self.past[i - 1]).3) / span;
            virial = virial.max((rate - 2.0 * k - w).abs() / scale);
        }
        vec![
            proved("Total momentum does not change", &format!("{NS}.hasDerivAt_momentum"), push, 1e-4),
            proved("The virial follows 2K + F·r", &format!("{NS}.hasDerivAt_virial"), virial, 2e-2),
            standard("Energy is conserved", energy, 2e-2),
        ]
    }
}
