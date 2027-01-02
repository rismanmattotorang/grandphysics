use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const LAST: f64 = 12.0;
/// The channel is used this often in each second.
const PACE: f64 = 0.5;
/// Share of the true state A that the test may miss.
const MISS: f64 = 0.1;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "noisy-channel",
            title: "A noisy quantum line",
            domain: Domain::Quantum,
            idea: "Every use of a noisy line squeezes the ball of states. What is squeezed together cannot be told apart.",
            explore: &[
                "Compare the three kinds of noise. Two of them leave one direction alone.",
                "Watch the two states A and B. They come closer, and the best test confuses them more often.",
                "Follow the quantum information. Once it is below zero, this simple way to send qubits fails.",
            ],
            equation: r"\Lambda(\rho) = \sum_k K_k\,\rho\,K_k^\dagger",
            duration: LAST,
        },
        vec![
            choice("kind", "Noise", &["Flips the bit", "Flips the phase", "Flips anything"]),
            param("p", "p", "Chance of a flip at each use", "", [0.0, 0.5, 0.01], 0.08),
            param("angle", "θ", "Angle between A and B", "°", [10.0, 180.0, 5.0], 90.0),
        ],
        vec![
            defines("CPTPMap.of_kraus_CPTPMap", "A channel from its operators K."),
            checks(
                "OptimalHypothesisRate.optimalHypothesisRate_antitone",
                "No channel makes two states easier to tell apart.",
            ),
            defines("OptimalHypothesisRate", "How often the best test takes B for A."),
            defines("coherentInfo", "The quantum information that survives."),
            defines("CPTPMap.quantumCapacity", "The best rate of any code. PhysLib does not compute it yet."),
            checks("CPTPMap.zero_le_quantumCapacity", "It is never below zero."),
        ],
    )
}

struct Line {
    /// Factors for the three directions of the ball at one use.
    shrink: [f64; 3],
    /// Chances of no flip and of the three flips X, Y, Z.
    flips: [f64; 4],
    a: [f64; 3],
    b: [f64; 3],
}

pub fn open(params: &Params, _: f64) -> Box<dyn Scene> {
    let p = params["p"];
    let q = 1.0 - 2.0 * p;
    let (shrink, flips) = match params["kind"] as usize {
        0 => ([1.0, q, q], [1.0 - p, p, 0.0, 0.0]),
        1 => ([q, q, 1.0], [1.0 - p, 0.0, 0.0, p]),
        _ => ([1.0 - 4.0 * p / 3.0; 3], [1.0 - p, p / 3.0, p / 3.0, p / 3.0]),
    };
    let half = 0.5 * params["angle"].to_radians();
    // Both states lean away from the middle between up and front.
    let at = |d: f64| {
        let (s, c) = (std::f64::consts::FRAC_PI_4 + d).sin_cos();
        [c, 0.0, s]
    };
    Box::new(Line { shrink, flips, a: at(half), b: at(-half) })
}

/// The chance that the best test takes `b` for `a`, when it must recognize `a` with chance 1 − MISS.
/// This is the dual form max over λ of λ(1 − MISS) − tr(λρ − σ)₊, which is concave in λ.
fn confusion(a: [f64; 3], b: [f64; 3]) -> f64 {
    let gain = |x: f64| {
        let v = (0..3).map(|i| (x * a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
        let plus = (0.5 * (x - 1.0 + v)).max(0.0) + (0.5 * (x - 1.0 - v)).max(0.0);
        x * (1.0 - MISS) - plus
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    while gain(2.0 * hi) > gain(hi) && hi < 1e6 {
        hi *= 2.0;
    }
    hi *= 2.0;
    for _ in 0..200 {
        let (x, y) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if gain(x) < gain(y) { lo = x } else { hi = y }
    }
    gain(0.5 * (lo + hi)).clamp(0.0, 1.0)
}

impl Line {
    fn after(&self, uses: f64, v: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| self.shrink[i].powf(uses) * v[i])
    }
    /// Coherent information in qubits for half of a fully entangled pair.
    fn survives(&self, uses: f64) -> f64 {
        let [x, y, z] = self.after(uses, [1.0; 3]);
        // The pair ends in a mixture of the four Bell states with these chances.
        let four = [1.0 + x + y + z, 1.0 + x - y - z, 1.0 - x + y - z, 1.0 - x - y + z].map(|v| (0.25 * v).max(0.0));
        1.0 + four.iter().filter(|q| **q > 0.0).map(|q| q * q.log2()).sum::<f64>()
    }
    fn confused(&self, uses: f64) -> f64 {
        confusion(self.after(uses, self.a), self.after(uses, self.b))
    }
}

impl Scene for Line {
    fn frame(&self, t: f64) -> Frame {
        let uses = PACE * t;
        let see = |p: [f64; 3]| project(p, 0.5, 0.3);
        let mut prims = vec![line(circle([0.0, 0.0], 1.0), Ink::Muted, 1.5)];
        let rings = |squeeze: bool, ink: Ink, w: f64, prims: &mut Vec<gp_scene::Prim>| {
            for k in -2..=2 {
                let (r, h) = (30.0 * f64::from(k)).to_radians().sin_cos();
                for flat in [true, false] {
                    let pts = (0..=60).map(|i| {
                        let (s, c) = (6.0 * f64::from(i)).to_radians().sin_cos();
                        let p = if flat { [h * c, h * s, r] } else { [r, h * c, h * s] };
                        see(if squeeze { self.after(uses, p) } else { p })
                    });
                    prims.push(line(pts.collect(), ink, w));
                }
            }
        };
        rings(false, Ink::Faint, 1.0, &mut prims);
        rings(true, Ink::Primary, 1.5, &mut prims);
        for (v, name, ink) in [(self.a, "A", Ink::Secondary), (self.b, "B", Ink::Warm)] {
            let tip = see(self.after(uses, v));
            prims.push(dashed(vec![see(v), tip], ink, 1.5));
            prims.push(arrow([0.0, 0.0], tip, ink));
            prims.push(disc(tip, 6.0, ink));
            let out = see(v);
            prims.push(label([1.1 * out[0], 1.1 * out[1]], name, Ink::Text));
        }
        Frame {
            t,
            panels: vec![stage("All states of a qubit, before and after the line", [-1.3, -1.25, 1.3, 1.25], prims)],
            readouts: vec![
                readout("Uses of the line", uses, ""),
                readout("B taken for A", 100.0 * self.confused(uses), "%"),
                readout("Quantum information left", self.survives(uses), "qubit"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn(f64) -> f64| curve(0.0, LAST, 72, |t| f(PACE * t));
        vec![
            timeline(
                "How often the best test takes B for A",
                "%",
                vec![series("Mistakes", Ink::Warm, over(&|u| 100.0 * self.confused(u)))],
            ),
            timeline(
                "Quantum information left",
                "qubit",
                vec![
                    series("Coherent information", Ink::Primary, over(&|u| self.survives(u))),
                    series("Zero", Ink::Muted, vec![[0.0, 0.0], [LAST, 0.0]]),
                ],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Each further use may only raise the confusion. The search for it is good to about 1e-12.
        let steps: Vec<f64> = (0..=6).map(|n| self.confused(f64::from(n))).collect();
        let fell = steps.windows(2).map(|w| w[0] - w[1]).fold(0.0, f64::max);
        // A flip K = X, Y or Z turns the arrow by half a turn around its axis. Average the turned arrows.
        let signs = [[1.0, 1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]];
        let apply = |v: [f64; 3]| -> [f64; 3] {
            std::array::from_fn(|i| (0..4).map(|k| self.flips[k] * signs[k][i] * v[i]).sum())
        };
        let mut v = [0.48, 0.6, 0.64];
        for _ in 0..5 {
            v = apply(v);
        }
        let w = self.after(5.0, [0.48, 0.6, 0.64]);
        let miss = (0..3).map(|i| (v[i] - w[i]).abs()).fold(0.0, f64::max);
        vec![
            proved(
                "No use of the line separates A from B",
                "OptimalHypothesisRate.optimalHypothesisRate_antitone",
                fell,
                1e-9,
            ),
            standard("Five random flips in turn squeeze the ball as drawn", miss, 1e-14),
        ]
    }
}
