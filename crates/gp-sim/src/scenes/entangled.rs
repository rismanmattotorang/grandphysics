use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::{FRAC_PI_2, SQRT_2};

const ROUNDS: usize = 4000;
const LAST: f64 = 12.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "entangled-pair",
            title: "Two particles, one state",
            domain: Domain::Quantum,
            idea: "Two entangled particles agree more often than any plan made in advance allows.",
            explore: &[
                "Let it run. The score settles above 2, which no plan made in advance can reach.",
                "Lower the entanglement to zero. The score falls below 2, and each particle has a state of its own.",
                "Turn the detectors. At 45° the score is highest, and it never goes above 2√2.",
            ],
            equation: r"|\psi\rangle = \cos\alpha\,|00\rangle + \sin\alpha\,|11\rangle",
            duration: LAST,
        },
        vec![
            param("link", "C", "Entanglement", "", [0.0, 1.0, 0.05], 1.0),
            param("tilt", "β", "Tilt of the right detector", "°", [0.0, 90.0, 5.0], 45.0),
        ],
        vec![
            defines("Ket.IsEntangled", "A pair state that is no product of two states."),
            defines("Ket.MES", "The fully entangled pair, here C = 1."),
            checks("Ket.MES_isEntangled", "That pair is entangled."),
            defines("POVM.measure", "The chances of the results of a measurement."),
            checks("Sᵥₙ_pure_complement", "Both halves of a pure pair know equally little."),
        ],
    )
}

struct Round {
    /// Which of the two positions each detector took.
    set: [usize; 2],
    got: [f64; 2],
}

struct Pair {
    /// Amplitudes of |00⟩ and |11⟩.
    amp: [f64; 2],
    left: [f64; 2],
    right: [f64; 2],
    rounds: Vec<Round>,
    /// Score after each round, once every pair of positions has occurred.
    score: Vec<f64>,
}

/// A unit state with its arrow at `angle` from the top, for the result +1 or −1.
fn outcome(angle: f64, result: f64) -> [f64; 2] {
    let (s, c) = (0.5 * angle).sin_cos();
    if result > 0.0 { [c, s] } else { [-s, c] }
}

/// The sign of each pair of positions in the score.
fn sign(set: [usize; 2]) -> f64 {
    if set == [1, 1] { -1.0 } else { 1.0 }
}

impl Pair {
    /// Chance of two results, as the square of the overlap with the state.
    fn chance(&self, set: [usize; 2], got: [f64; 2]) -> f64 {
        let (a, b) = (outcome(self.left[set[0]], got[0]), outcome(self.right[set[1]], got[1]));
        (self.amp[0] * a[0] * b[0] + self.amp[1] * a[1] * b[1]).powi(2)
    }
    /// Mean of the product of both results.
    fn agree(&self, set: [usize; 2]) -> f64 {
        let all = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]];
        all.iter().map(|g| g[0] * g[1] * self.chance(set, *g)).sum()
    }
    fn exact(&self) -> f64 {
        [[0, 0], [0, 1], [1, 0], [1, 1]].iter().map(|s| sign(*s) * self.agree(*s)).sum()
    }
    /// Entropy of one half in bits.
    fn half(&self) -> f64 {
        self.amp.iter().map(|a| a * a).filter(|p| *p > 1e-15).map(|p| -p * p.log2()).sum()
    }
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let alpha = 0.5 * p["link"].asin();
    let b = p["tilt"].to_radians();
    let mut pair = Pair {
        amp: [alpha.cos(), alpha.sin()],
        left: [0.0, FRAC_PI_2],
        right: [b, -b],
        rounds: Vec::with_capacity(ROUNDS),
        score: Vec::with_capacity(ROUNDS),
    };
    let mut rng = Rng(83);
    let (mut sum, mut count) = ([[0.0; 2]; 2], [[0.0; 2]; 2]);
    for _ in 0..ROUNDS {
        let set = [usize::from(rng.unit() < 0.5), usize::from(rng.unit() < 0.5)];
        let mut u = rng.unit();
        let mut got = [-1.0, -1.0];
        for g in [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0]] {
            let c = pair.chance(set, g);
            if u < c {
                got = g;
                break;
            }
            u -= c;
        }
        sum[set[0]][set[1]] += got[0] * got[1];
        count[set[0]][set[1]] += 1.0;
        let mean = |i: usize, j: usize| if count[i][j] > 0.0 { sum[i][j] / count[i][j] } else { 0.0 };
        pair.score.push(mean(0, 0) + mean(0, 1) + mean(1, 0) - mean(1, 1));
        pair.rounds.push(Round { set, got });
    }
    Box::new(pair)
}

impl Scene for Pair {
    fn frame(&self, t: f64) -> Frame {
        // The first rounds are slow enough to follow.
        let n = (1.0 + 2.0 * t + (ROUNDS as f64 - 30.0) * (t / (0.95 * LAST)).powi(3)) as usize;
        let n = n.min(ROUNDS);
        let now = &self.rounds[n - 1];
        let mut prims = vec![
            dashed(vec![[-1.3, 0.0], [1.3, 0.0]], Ink::Faint, 1.5),
            disc([0.0, 0.0], 9.0, Ink::Warm),
            label([0.0, -0.3], "source", Ink::Muted),
        ];
        for (side, x, angles) in [(0, -2.0, self.left), (1, 2.0, self.right)] {
            prims.push(line(circle([x, 0.0], 0.7), Ink::Muted, 1.5));
            for (k, a) in angles.iter().enumerate() {
                let (s, c) = a.sin_cos();
                let used = k == now.set[side];
                let (ink, w) = if used { (Ink::Text, 3.0) } else { (Ink::Faint, 1.5) };
                prims.push(line(vec![[x - 0.7 * s, -0.7 * c], [x + 0.7 * s, 0.7 * c]], ink, w));
                if used {
                    let g = now.got[side];
                    let ink = if g > 0.0 { Ink::Primary } else { Ink::Secondary };
                    prims.push(disc([x + 0.7 * g * s, 0.7 * g * c], 9.0, ink));
                }
            }
        }
        let same = now.got[0] == now.got[1];
        prims.push(label([0.0, 1.0], if same { "same result" } else { "opposite results" }, Ink::Text));
        let from = 20;
        let shown = |k: usize| [k as f64, self.score[k - 1]];
        let step = (n / 300).max(1);
        let mut run: Vec<_> = (from..=n).step_by(step).map(shown).collect();
        if n > from {
            run.push(shown(n));
        }
        let wide = (1.1 * n as f64).max(60.0);
        let level = |y: f64| vec![[0.0, y], [wide, y]];
        let score = vec![
            dashed(level(2.0), Ink::Warm, 2.0),
            dashed(level(2.0 * SQRT_2), Ink::Muted, 1.5),
            line(run, Ink::Primary, 2.5),
            label([0.75 * wide, 1.82], "limit for plans", Ink::Text),
            label([0.75 * wide, 2.0 * SQRT_2 + 0.1], "limit of quantum physics", Ink::Muted),
        ];
        Frame {
            t,
            panels: vec![
                stage("Each detector picks one of two positions at random", [-3.0, -1.2, 3.0, 1.3], prims),
                graph("Score of the agreement", [0.0, 0.0, wide, 3.4], ["pairs measured", "score"], score),
            ],
            readouts: vec![
                readout("Score so far", self.score[n - 1], ""),
                readout("Score, exact", self.exact(), ""),
                readout("Entropy of one half", self.half(), "bit"),
                readout("Pairs measured", n as f64, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let at = |deg: f64| {
            Pair { right: [deg.to_radians(), -deg.to_radians()], rounds: vec![], score: vec![], ..*self }.exact()
        };
        vec![chart(
            "Score at every tilt",
            "tilt of the right detector (°)",
            "score",
            vec![
                series("This pair", Ink::Primary, curve(0.0, 90.0, 90, at)),
                series("Limit for plans", Ink::Warm, vec![[0.0, 2.0], [90.0, 2.0]]),
                series("Now", Ink::Muted, vec![[self.right[0].to_degrees(), 0.0], [self.right[0].to_degrees(), 3.0]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Turn each half on its own, so that the two halves look different, then trace out one at a time.
        let turn = |a: f64| [[a.cos(), -a.sin()], [a.sin(), a.cos()]];
        let (u, v) = (turn(0.3), turn(1.1));
        let psi = |i: usize, j: usize| (0..2).map(|k| self.amp[k] * u[i][k] * v[j][k]).sum::<f64>();
        let entropy = |left: bool| {
            let m = |i: usize, j: usize| {
                (0..2).map(|k| if left { psi(i, k) * psi(j, k) } else { psi(k, i) * psi(k, j) }).sum::<f64>()
            };
            let (mid, off) = (0.5 * (m(0, 0) + m(1, 1)), (0.5 * (m(0, 0) - m(1, 1))).hypot(m(0, 1)));
            [mid + off, mid - off].iter().filter(|p| **p > 1e-15).map(|p| -p * p.log2()).sum::<f64>()
        };
        // All positions of both detectors in steps of 10°, for the bound of Tsirelson.
        let corr = |a: f64, b: f64| a.cos() * b.cos() + 2.0 * self.amp[0] * self.amp[1] * a.sin() * b.sin();
        let mut most: f64 = 0.0;
        for k in 0..18 * 18 * 18 {
            let [a, b, c] = [k % 18, k / 18 % 18, k / 324].map(|i| f64::from(i * 10).to_radians());
            most = most.max((corr(0.0, a) + corr(0.0, b) + corr(c, a) - corr(c, b)).abs());
        }
        let spread: f64 = [[0, 0], [0, 1], [1, 0], [1, 1]].iter().map(|s| 1.0 - self.agree(*s).powi(2)).sum();
        let error = (spread / (ROUNDS as f64 / 4.0)).sqrt().max(1e-9);
        vec![
            proved(
                "Both halves have the same entropy",
                "Sᵥₙ_pure_complement",
                (entropy(true) - entropy(false)).abs(),
                1e-12,
            ),
            standard("No position of the detectors beats 2√2", (most - 2.0 * SQRT_2).max(0.0), 1e-12),
            standard(
                "The rounds agree within 4 standard errors",
                (self.score[ROUNDS - 1] - self.exact()).abs() / error,
                4.0,
            ),
        ]
    }
}
