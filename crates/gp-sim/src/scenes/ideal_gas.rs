use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "ideal-gas",
            title: "Ideal gas",
            domain: Domain::Thermal,
            idea: "Pressure is nothing but countless tiny collisions with the walls.",
            explore: &[
                "Double the temperature. Particles move only √2 times faster, yet pressure doubles.",
                "Shrink the box. The same particles hit the walls more often.",
                "Use few particles and watch the pressure become jumpy.",
            ],
            equation: r"PV = Nk_BT",
            duration: 20.0,
        },
        vec![
            param("n", "N", "Particles", "", [50.0, 2000.0, 50.0], 600.0),
            param("temp", "T", "Temperature", "", [0.2, 4.0, 0.1], 1.0),
            param("side", "L", "Box side", "", [1.0, 3.0, 0.1], 2.0),
        ],
        vec![
            defines("IdealGas", "N free particles in a box of volume V, in units with k_B = 1."),
            checks("IdealGas.ideal_gas_law", "P·V = N·T."),
        ],
    )
}

struct Gas {
    side: f64,
    temp: f64,
    duration: f64,
    pos: Vec<[f64; 3]>,
    vel: Vec<[f64; 3]>,
}

/// SplitMix64. Seeded, so every run of a scene is identical.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.unit()).ln()).sqrt() * (std::f64::consts::TAU * self.unit()).cos()
    }
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (n, temp, side) = (p["n"] as usize, p["temp"], p["side"]);
    let mut rng = Rng(7);
    let pos = (0..n).map(|_| std::array::from_fn(|_| rng.unit() * side)).collect();
    let mut vel: Vec<[f64; 3]> = (0..n).map(|_| std::array::from_fn(|_| rng.normal())).collect();
    // Scale each axis to ⟨v²⟩ = T exactly, so N is the only source of noise.
    for axis in 0..3 {
        let mean = vel.iter().map(|v| v[axis] * v[axis]).sum::<f64>() / n as f64;
        let scale = (temp / mean).sqrt();
        vel.iter_mut().for_each(|v| v[axis] *= scale);
    }
    Box::new(Gas { side, temp, duration, pos, vel })
}

impl Gas {
    /// Free flight between mirrors, solved in closed form by unfolding.
    fn place(&self, i: usize, axis: usize, t: f64) -> f64 {
        let u = (self.pos[i][axis] + self.vel[i][axis] * t).rem_euclid(2.0 * self.side);
        if u > self.side { 2.0 * self.side - u } else { u }
    }
    /// Wall hits on one axis up to time `t`: crossings of multiples of `L`.
    fn hits(&self, i: usize, axis: usize, t: f64) -> f64 {
        let end = self.pos[i][axis] + self.vel[i][axis] * t;
        (end / self.side).floor().abs()
    }
    /// Momentum delivered to all six walls, per area and time.
    fn pressure(&self, t: f64) -> f64 {
        let t = t.max(0.05);
        let impulse: f64 = (0..self.pos.len())
            .flat_map(|i| (0..3).map(move |a| (i, a)))
            .map(|(i, a)| 2.0 * self.vel[i][a].abs() * self.hits(i, a, t))
            .sum();
        impulse / (6.0 * self.side * self.side * t)
    }
    fn ideal(&self) -> f64 {
        self.pos.len() as f64 * self.temp / self.side.powi(3)
    }
    fn speed_histogram(&self) -> Vec<[f64; 2]> {
        let (bins, top) = (24, 4.5 * self.temp.sqrt());
        let mut count = vec![0.0; bins];
        for v in &self.vel {
            let s = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if let Some(c) = count.get_mut((s / top * bins as f64) as usize) {
                *c += 1.0;
            }
        }
        let w = top / bins as f64;
        count.iter().enumerate().map(|(i, c)| [(i as f64 + 0.5) * w, c / (self.vel.len() as f64 * w)]).collect()
    }
}

impl Scene for Gas {
    fn frame(&self, t: f64) -> Frame {
        let l = self.side;
        let pts: Vec<_> = (0..self.pos.len()).map(|i| [self.place(i, 0, t), self.place(i, 1, t)]).collect();
        let cloud = (0..self.pos.len()).map(|i| std::array::from_fn(|a| (self.place(i, a, t) / l) as f32)).collect();
        let tracer: Vec<_> = (0..40)
            .map(|k| (t - f64::from(k) * 0.02).max(0.0))
            .map(|u| [self.place(0, 0, u), self.place(0, 1, u)])
            .collect();
        let m = 1.6;
        let p = self.pressure(t);
        Frame {
            t,
            panels: vec![stage(
                "Box seen from the side",
                [l / 2.0 - m, l / 2.0 - m, l / 2.0 + m, l / 2.0 + m],
                vec![
                    gp_scene::Prim::Dots { pts: pts.clone(), r: 2.2, ink: Ink::Secondary },
                    line(tracer, Ink::Warm, 1.5),
                    disc(pts[0], 5.0, Ink::Warm),
                    line(vec![[0.0, 0.0], [l, 0.0], [l, l], [0.0, l], [0.0, 0.0]], Ink::Muted, 2.5),
                ],
            )],
            readouts: vec![
                readout("Measured pressure", p, ""),
                readout("N·T/V", self.ideal(), ""),
                readout("Typical speed", (3.0 * self.temp).sqrt(), ""),
            ],
            cloud,
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let times = || (1..=150).map(|i| f64::from(i) / 150.0 * self.duration);
        let a = (2.0 / std::f64::consts::PI).sqrt() * self.temp.powf(-1.5);
        vec![
            timeline(
                "Pressure from wall hits",
                "pressure",
                vec![
                    series("Measured", Ink::Primary, times().map(|t| [t, self.pressure(t)]).collect()),
                    series("N·T/V", Ink::Warm, vec![[0.0, self.ideal()], [self.duration, self.ideal()]]),
                ],
            ),
            chart(
                "Speeds",
                "speed",
                "share per unit speed",
                vec![
                    series("This gas", Ink::Secondary, self.speed_histogram()),
                    series(
                        "Maxwell–Boltzmann",
                        Ink::Warm,
                        curve(0.0, 4.5 * self.temp.sqrt(), 90, |v| a * v * v * (-v * v / (2.0 * self.temp)).exp()),
                    ),
                ],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Each hit count is within one of |v|t/L, so the relative error is at
        // most L·Σ|v| / (t·Σv²). Cauchy–Schwarz with Σv² = NT bounds that by
        // L/(t√T).
        let tol = self.side / (self.duration * self.temp.sqrt());
        vec![proved(
            "P·V = N·T",
            "IdealGas.ideal_gas_law",
            (self.pressure(self.duration) / self.ideal() - 1.0).abs(),
            tol,
        )]
    }
}
