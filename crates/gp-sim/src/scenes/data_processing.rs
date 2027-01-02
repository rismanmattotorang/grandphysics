use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const LAST: f64 = 10.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "noise-hides-differences",
            title: "Noise hides differences",
            domain: Domain::Quantum,
            idea: "Send two states through the same noise and they become harder to tell apart, never easier.",
            explore: &[
                "Try all three kinds of noise. The difference falls each time, and the arrows end in different places.",
                "Choose phase noise and set the angle to 180°. Both states stand upright, and this noise cannot touch them.",
                "Choose the loss of energy. Both arrows end at the top, so nothing of the difference is left.",
            ],
            equation: r"\begin{gathered} D(\rho\|\sigma) = \operatorname{tr}\rho(\ln\rho-\ln\sigma) \\ D(\Phi\rho\|\Phi\sigma) \le D(\rho\|\sigma) \end{gathered}",
            duration: LAST,
        },
        vec![
            choice("kind", "Noise", &["In all directions", "Phase only", "Loss of energy"]),
            param("angle", "θ", "Angle between the states", "°", [0.0, 180.0, 5.0], 100.0),
            param("pure", "r", "Length of both arrows", "", [0.1, 0.98, 0.02], 0.9),
            param("rate", "γ", "Strength of the noise", "1/s", [0.0, 1.0, 0.02], 0.3),
        ],
        vec![
            defines("qRelativeEnt", "How well many copies of ρ can be told from σ."),
            checks("sandwichedRenyiEntropy_DPI", "No physical process makes it larger. Here with α = 1."),
            checks("pinching_pythagoras", "Measuring along σ splits it into two parts that add up."),
            defines("MState.fidelity", "How much two states overlap."),
            checks("MState.fidelity_le_one", "The overlap is at most 1."),
            defines("TrDistance", "How well one copy can be told apart."),
        ],
    )
}

type Arrow = [f64; 2];

struct Pair {
    kind: usize,
    rate: f64,
    start: [Arrow; 2],
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let half = 0.5 * p["angle"].to_radians();
    let r = p["pure"];
    // Around the horizontal, so that 180° makes both arrows upright.
    let start = [[r * half.cos(), r * half.sin()], [r * half.cos(), -r * half.sin()]];
    Box::new(Pair { kind: p["kind"] as usize, rate: p["rate"], start })
}

fn dot(a: Arrow, b: Arrow) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn length(a: Arrow) -> f64 {
    dot(a, a).sqrt().min(1.0 - 1e-15)
}

/// The relative entropy of two qubits in nats, from the eigenvalues (1 ± |r|)/2 of a state with the arrow r.
fn relative(a: Arrow, b: Arrow) -> f64 {
    let (r, s) = (length(a), length(b));
    // atanh(x)/x, which tends to 1 for a short arrow.
    let slope = |x: f64| if x < 1e-6 { 1.0 } else { x.atanh() / x };
    0.5 * ((1.0 - r * r) / (1.0 - s * s)).ln() + r * r * slope(r) - dot(a, b) * slope(s)
}

/// The trace of |√ρ √σ| for two qubits.
fn fidelity(a: Arrow, b: Arrow) -> f64 {
    let mixed = (1.0 - dot(a, a)) * (1.0 - dot(b, b));
    (0.5 * (1.0 + dot(a, b) + mixed.max(0.0).sqrt())).sqrt()
}

fn distance(a: Arrow, b: Arrow) -> f64 {
    0.5 * (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Pair {
    /// Each kind of noise is a channel for every t, and running it longer is the same as running it again.
    fn after(&self, [x, z]: Arrow, t: f64) -> Arrow {
        let left = (-self.rate * t).exp();
        match self.kind {
            0 => [left * x, left * z],
            1 => [left * x, z],
            _ => [left.sqrt() * x, 1.0 - left + left * z],
        }
    }
    fn at(&self, t: f64) -> [Arrow; 2] {
        self.start.map(|a| self.after(a, t))
    }
    fn read(&self, t: f64, f: fn(Arrow, Arrow) -> f64) -> f64 {
        let [a, b] = self.at(t);
        f(a, b)
    }
}

impl Scene for Pair {
    fn frame(&self, t: f64) -> Frame {
        let t = t.clamp(0.0, LAST);
        let mut prims = vec![
            line(circle([0.0, 0.0], 1.0), Ink::Muted, 1.5),
            line(vec![[0.0, -1.0], [0.0, 1.0]], Ink::Faint, 1.0),
            line(vec![[-1.0, 0.0], [1.0, 0.0]], Ink::Faint, 1.0),
        ];
        // Where the noise takes the whole ball.
        let edge = circle([0.0, 0.0], 1.0).iter().map(|p| self.after(*p, t)).collect();
        prims.push(gp_scene::Prim::Area { pts: edge, ink: Ink::Tertiary, alpha: 0.18 });
        let now = self.at(t);
        for (k, ink) in [Ink::Primary, Ink::Secondary].into_iter().enumerate() {
            let trail = curve(0.0, t.max(1e-6), 80, |u| u).iter().map(|p| self.at(p[0])[k]).collect();
            prims.extend([dashed(trail, ink, 1.5), arrow([0.0, 0.0], now[k], ink), disc(now[k], 6.0, ink)]);
        }
        prims.push(dashed(vec![now[0], now[1]], Ink::Text, 1.5));
        Frame {
            t,
            panels: vec![stage("Both states in a slice of the ball", [-1.25, -1.15, 1.25, 1.15], prims)],
            readouts: vec![
                readout("Relative entropy", self.read(t, relative), "nat"),
                readout("Right guesses from one copy", 50.0 * (1.0 + self.read(t, distance)), "%"),
                readout("Overlap (fidelity)", self.read(t, fidelity), ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: fn(Arrow, Arrow) -> f64| curve(0.0, LAST, 160, |t| self.read(t, f));
        vec![
            timeline(
                "What many copies can tell",
                "nat",
                vec![series("Relative entropy", Ink::Primary, over(relative))],
            ),
            timeline(
                "What one copy can tell",
                "value",
                vec![
                    series("Distance", Ink::Secondary, over(distance)),
                    series("Overlap", Ink::Tertiary, over(fidelity)),
                ],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let steps = 400;
        let times = || (0..steps).map(|i| LAST * f64::from(i) / f64::from(steps));
        let rise = |f: fn(Arrow, Arrow) -> f64, sign: f64| {
            times().map(|t| sign * (self.read(t + LAST / f64::from(steps), f) - self.read(t, f))).fold(0.0, f64::max)
        };
        let split = times()
            .map(|t| {
                let [a, b] = self.at(t);
                let s = dot(b, b).max(1e-300);
                // The measurement along σ keeps the part of the arrow along σ.
                let kept = [b[0] * dot(a, b) / s, b[1] * dot(a, b) / s];
                (relative(a, b) - relative(a, kept) - relative(kept, b)).abs()
            })
            .fold(0.0, f64::max);
        let over = times().map(|t| self.read(t, fidelity) - 1.0).fold(0.0, f64::max);
        vec![
            proved("Noise never raises the relative entropy", "sandwichedRenyiEntropy_DPI", rise(relative, 1.0), 1e-12),
            proved("Measuring along σ splits it into two parts", "pinching_pythagoras", split, 1e-11),
            proved("The overlap stays at or below 1", "MState.fidelity_le_one", over, 1e-14),
            standard("Noise never helps with one copy either", rise(distance, 1.0), 1e-14),
            standard("The overlap never falls", rise(fidelity, -1.0), 1e-14),
        ]
    }
}
