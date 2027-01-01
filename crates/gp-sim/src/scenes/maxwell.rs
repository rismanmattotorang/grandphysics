use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::PI;

const NS: &str = "KineticTheory";
const COUNT: usize = 900;
const RATE: f64 = 20.0;
const BINS: usize = 24;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "molecular-speeds",
            title: "Speeds in a gas",
            domain: Domain::Thermal,
            idea: "Start every molecule at the same speed. A few collisions later, one curve describes them all.",
            explore: &[
                "Watch the first four seconds. The spike melts into the curve and never comes back.",
                "Make the molecules four times as heavy. They move at half the speed.",
                "Double the temperature. The curve gets wider, and a few molecules become very fast.",
            ],
            equation: r"f(v) = \frac{n}{(\sqrt\pi\,v_T)^3}\,e^{-v^2/v_T^2}",
            duration: 12.0,
        },
        vec![
            param("temp", "T", "Temperature", "", [0.3, 3.0, 0.1], 1.0),
            param("mass", "m", "Mass of a molecule", "", [0.5, 4.0, 0.1], 1.0),
        ],
        vec![
            defines(&format!("{NS}.VelocityDistribution.maxwellian"), "The curve, in units with k_B = 1."),
            defines(&format!("{NS}.thermalSpeed"), "The speed scale √(2k_BT/m)."),
            checks(&format!("{NS}.integral_norm_mul_maxwellian"), "The mean speed is 2/√π times that scale."),
            checks(&format!("{NS}.VelocityDistribution.pressure_maxwellian"), "The pressure is n·k_B·T."),
            checks(
                &format!("{NS}.VelocityDistribution.entropyDensity_le_entropyDensity_maxwellian"),
                "No other distribution with this energy has more entropy. That is why collisions lead here.",
            ),
        ],
    )
}

/// Velocities in units of the thermal speed, so one run serves every temperature and mass.
struct Gas {
    temp: f64,
    mass: f64,
    /// Two of the three velocity components of every molecule, at each step.
    shots: Vec<Vec<[f64; 2]>>,
    /// Share of the molecules in each speed bin, at each step.
    bins: Vec<[f64; BINS]>,
    mean: Vec<f64>,
    /// Relative change of the energy over the run.
    drift: f64,
}

const TOP: f64 = 3.0;

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let mut rng = Rng(29);
    let mut way = || {
        let z = 2.0 * rng.unit() - 1.0;
        let (s, c) = (2.0 * PI * rng.unit()).sin_cos();
        let r = (1.0 - z * z).sqrt();
        [r * c, r * s, z]
    };
    // Mean energy 3/2 in units where v_T = 1 means v² = 3/2 for everyone.
    let mut v: Vec<[f64; 3]> = (0..COUNT).map(|_| way().map(|x| x * 1.5f64.sqrt())).collect();
    let norm = |v: &[f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let energy = |v: &[[f64; 3]]| v.iter().map(|v| norm(v).powi(2)).sum::<f64>();
    let before = energy(&v);
    let (mut shots, mut bins, mut mean) = (vec![], vec![], vec![]);
    let mut pick = Rng(31);
    for _ in 0..=(duration * RATE) as usize {
        shots.push(v.iter().map(|v| [v[0], v[1]]).collect());
        let mut b = [0.0; BINS];
        for s in v.iter().map(norm) {
            b[((s / TOP * BINS as f64) as usize).min(BINS - 1)] += 1.0 / COUNT as f64;
        }
        bins.push(b);
        mean.push(v.iter().map(norm).sum::<f64>() / COUNT as f64);
        // Elastic collisions between equal masses: the relative velocity turns, nothing else changes.
        for _ in 0..COUNT / 25 {
            let (i, j) = ((pick.unit() * COUNT as f64) as usize, (pick.unit() * COUNT as f64) as usize);
            if i == j {
                continue;
            }
            let (a, b) = (v[i], v[j]);
            let half = 0.5 * norm(&std::array::from_fn(|k| a[k] - b[k]));
            let d = way();
            v[i] = std::array::from_fn(|k| 0.5 * (a[k] + b[k]) + half * d[k]);
            v[j] = std::array::from_fn(|k| 0.5 * (a[k] + b[k]) - half * d[k]);
        }
    }
    let drift = (energy(&v) / before - 1.0).abs();
    Box::new(Gas { temp: p["temp"], mass: p["mass"], shots, bins, mean, drift })
}

/// Share of molecules per unit of speed, for thermal speed 1.
fn speeds(v: f64) -> f64 {
    4.0 / PI.sqrt() * v * v * (-v * v).exp()
}

impl Gas {
    fn scale(&self) -> f64 {
        (2.0 * self.temp / self.mass).sqrt()
    }
    fn step(&self, t: f64) -> usize {
        ((t * RATE) as usize).min(self.bins.len() - 1)
    }
}

impl Scene for Gas {
    fn frame(&self, t: f64) -> Frame {
        let (i, vt) = (self.step(t), self.scale());
        // The speed axis is fixed, so that a change of temperature or mass is visible.
        let (right, peak) = (6.0, (1.0 / vt).max(0.8));
        let wide = TOP * vt / BINS as f64;
        let mut prims: Vec<_> = self.bins[i]
            .iter()
            .enumerate()
            .map(|(k, share)| {
                let (x, h) = (k as f64 * wide, share / wide);
                gp_scene::Prim::Area {
                    pts: vec![[x, 0.0], [x + 0.92 * wide, 0.0], [x + 0.92 * wide, h], [x, h]],
                    ink: Ink::Primary,
                    alpha: 0.6,
                }
            })
            .collect();
        prims.push(line(curve(0.0, right, 200, |v| speeds(v / vt) / vt), Ink::Secondary, 2.5));
        let mean = self.mean[i] * vt;
        prims.push(dashed(vec![[mean, 0.0], [mean, peak]], Ink::Warm, 1.5));
        prims.push(label([mean, 0.94 * peak], "mean", Ink::Text));
        let dots = self.shots[i].iter().map(|v| [v[0] * vt, v[1] * vt]).collect();
        Frame {
            t,
            panels: vec![
                stage(
                    "Each dot is the velocity of one molecule",
                    [-4.5, -4.5, 4.5, 4.5],
                    vec![
                        line(vec![[-4.5, 0.0], [4.5, 0.0]], Ink::Faint, 1.0),
                        line(vec![[0.0, -4.5], [0.0, 4.5]], Ink::Faint, 1.0),
                        gp_scene::Prim::Dots { pts: dots, r: 2.0, ink: Ink::Primary },
                    ],
                ),
                graph(
                    "How many have which speed",
                    [0.0, 0.0, right, peak],
                    ["speed", "share per unit of speed"],
                    prims,
                ),
            ],
            readouts: vec![
                readout("Mean speed", mean, ""),
                readout("Mean speed, theorem", 2.0 / PI.sqrt() * vt, ""),
                readout("Energy of a molecule", 1.5 * self.temp, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let vt = self.scale();
        let sampled = self.mean.iter().enumerate().map(|(i, m)| [i as f64 / RATE, m * vt]).collect();
        let theorem = 2.0 / PI.sqrt() * vt;
        vec![timeline(
            "Mean speed",
            "speed",
            vec![
                series("Molecules", Ink::Primary, sampled),
                series("Theorem", Ink::Secondary, vec![[0.0, theorem], [12.0, theorem]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Simpson's rule on [0, 8] thermal speeds. What lies beyond is below 1e-25.
        let n = 2000;
        let sum = |f: &dyn Fn(f64) -> f64| {
            let h = 8.0 / f64::from(n);
            (0..=n)
                .map(|i| (if i == 0 || i == n { 1.0 } else { 2.0 + 2.0 * f64::from(i % 2) }) * f(f64::from(i) * h))
                .sum::<f64>()
                * h
                / 3.0
        };
        let vt = self.scale();
        let mean = (vt * sum(&|v| v * speeds(v)) / (2.0 * vt / PI.sqrt()) - 1.0).abs();
        let pressure = (self.mass * vt * vt * sum(&|v| v * v * speeds(v)) / 3.0 / self.temp - 1.0).abs();
        // The last third of the run, where each molecule has collided often. Speeds vary by 0.476 about the mean,
        // and about 24 steps separate independent pictures.
        let late = &self.mean[2 * self.mean.len() / 3..];
        let got = late.iter().sum::<f64>() / late.len() as f64;
        let error = 0.476 / ((COUNT * late.len()) as f64 / 24.0).sqrt();
        vec![
            proved("The curve has the stated mean speed", "KineticTheory.integral_norm_mul_maxwellian", mean, 1e-10),
            proved(
                "The curve has the pressure n·k_B·T",
                "KineticTheory.VelocityDistribution.pressure_maxwellian",
                pressure,
                1e-10,
            ),
            standard("Collisions keep the energy", self.drift, 1e-11),
            standard("The molecules agree within 4 standard errors", (got - 2.0 / PI.sqrt()).abs() / error, 4.0),
        ]
    }
}
