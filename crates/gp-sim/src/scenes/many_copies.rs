use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const MOST: usize = 300;
const LAST: f64 = 12.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "many-copies",
            title: "One clue is weak, a hundred are not",
            domain: Domain::Quantum,
            idea: "Each copy of a state adds a little evidence. The chance to be fooled shrinks by the same factor every time.",
            explore: &[
                "Play it. The two hills move apart, since chance grows more slowly than the number of copies.",
                "Move the two chances together. Now you need many more copies for the same certainty.",
                "Allow more misses. The start is easier, and in the long run the rate stays the same.",
            ],
            equation: r"\lim_{n\to\infty} -\tfrac1n \ln \beta_\varepsilon(\rho^{\otimes n}\|\sigma^{\otimes n}) = D(\rho\|\sigma)",
            duration: LAST,
        },
        vec![
            param("p", "p", "Chance of a click from ρ", "", [0.5, 0.95, 0.01], 0.6),
            param("q", "q", "Chance of a click from σ", "", [0.05, 0.45, 0.01], 0.4),
            param("miss", "ε", "Share of ρ you may miss", "", [0.01, 0.5, 0.01], 0.05),
        ],
        vec![
            defines("OptimalHypothesisRate", "The smallest chance β to take σ for ρ when at most ε of ρ is missed."),
            checks("qRelativeEnt_additive", "Independent copies add their relative entropies."),
            checks("sandwichedRenyiEntropy_DPI", "A test cannot find more than the states hold."),
            checks(
                "SteinsLemma.GeneralizedQSteinsLemma",
                "The rate has a limit, also when σ may come from a whole family. The picture has one σ.",
            ),
        ],
    )
}

struct Test {
    p: f64,
    q: f64,
    miss: f64,
    /// ln n!
    factorial: Vec<f64>,
    /// −ln β after each number of copies.
    evidence: Vec<f64>,
}

fn divergence(p: f64, q: f64) -> f64 {
    let part = |a: f64, b: f64| if a > 0.0 { a * (a / b).ln() } else { 0.0 };
    part(p, q) + part(1.0 - p, 1.0 - q)
}

impl Test {
    /// ln of the chance of `k` clicks from `n` copies.
    fn ln_chance(&self, n: usize, k: usize, p: f64) -> f64 {
        self.factorial[n] - self.factorial[k] - self.factorial[n - k]
            + k as f64 * p.ln()
            + (n - k) as f64 * (-p).ln_1p()
    }

    /// The best test says ρ above a number of clicks, and tosses a coin at that number.
    /// Returns the number, the share of that coin, and −ln β.
    fn best(&self, n: usize) -> (usize, f64, f64) {
        let mut missed = 0.0;
        let mut cut = 0;
        let mut here = self.ln_chance(n, 0, self.p).exp();
        while cut < n && missed + here < self.miss {
            missed += here;
            cut += 1;
            here = self.ln_chance(n, cut, self.p).exp();
        }
        let share = (1.0 - (self.miss - missed) / here).clamp(0.0, 1.0);
        // Terms beside the largest one, so that tiny chances keep their digits.
        let top = self.ln_chance(n, cut, self.q);
        let sum: f64 = (cut + 1..=n).map(|k| (self.ln_chance(n, k, self.q) - top).exp()).sum();
        (cut, share, -(top + (share + sum).ln()))
    }

    fn copies(t: f64) -> usize {
        (1.0 + (MOST - 1) as f64 * (t / (0.95 * LAST)).clamp(0.0, 1.0)) as usize
    }
}

pub fn open(params: &Params, _: f64) -> Box<dyn Scene> {
    let mut factorial = vec![0.0];
    for n in 1..=MOST {
        factorial.push(factorial[n - 1] + (n as f64).ln());
    }
    let mut test = Test { p: params["p"], q: params["q"], miss: params["miss"], factorial, evidence: vec![0.0] };
    test.evidence.extend((1..=MOST).map(|n| test.best(n).2).collect::<Vec<_>>());
    Box::new(test)
}

impl Scene for Test {
    fn frame(&self, t: f64) -> Frame {
        let n = Self::copies(t);
        let (cut, _, _) = self.best(n);
        let hill = |p: f64| -> Vec<[f64; 2]> {
            let spread = (p * (1.0 - p) / n as f64).sqrt().max(0.5 / n as f64);
            let (lo, hi) = ((p - 6.0 * spread).max(0.0), (p + 6.0 * spread).min(1.0));
            let (lo, hi) = ((lo * n as f64).floor() as usize, (hi * n as f64).ceil() as usize);
            let top = (0..=n).map(|k| self.ln_chance(n, k, p)).fold(f64::MIN, f64::max);
            (lo..=hi).map(|k| [k as f64 / n as f64, (self.ln_chance(n, k, p) - top).exp()]).collect()
        };
        let (a, b) = (hill(self.p), hill(self.q));
        let edge = (cut as f64 / n as f64).clamp(0.0, 1.0);
        let hills = vec![
            area(b.clone(), 0.0, Ink::Secondary, 0.25),
            line(b, Ink::Secondary, 2.0),
            area(a.clone(), 0.0, Ink::Primary, 0.25),
            line(a, Ink::Primary, 2.0),
            dashed(vec![[edge, 0.0], [edge, 1.12]], Ink::Text, 1.5),
            label([self.q, 1.05], "σ", Ink::Text),
            label([self.p, 1.05], "ρ", Ink::Text),
            label([0.9, 1.2], "say ρ", Ink::Text),
            label([0.1, 1.2], "say σ", Ink::Text),
        ];
        let d = divergence(self.p, self.q);
        let rate = self.evidence[n] / n as f64;
        Frame {
            t,
            panels: vec![graph(
                &format!("Share of clicks, {n} {}", if n == 1 { "copy" } else { "copies" }),
                [0.0, 0.0, 1.0, 1.3],
                ["share of clicks", "chance, each hill to its own top"],
                hills,
            )],
            readouts: vec![
                readout("Copies", n as f64, ""),
                readout("Chance to be fooled, power of ten", -self.evidence[n] / 10f64.ln(), ""),
                readout("Evidence from each copy", rate, "nat"),
                readout("Relative entropy", d, "nat"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let d = divergence(self.p, self.q);
        let time = |n: usize| 0.95 * LAST * (n - 1) as f64 / (MOST - 1) as f64;
        let rate = (1..=MOST).step_by(2).map(|n| [time(n), self.evidence[n] / n as f64]).collect();
        vec![timeline(
            "Evidence from each copy",
            "nat",
            vec![
                series("Best test", Ink::Primary, rate),
                series("Relative entropy", Ink::Secondary, vec![[0.0, d], [LAST, d]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let d = divergence(self.p, self.q);
        let many: f64 = (0..=MOST)
            .map(|k| {
                let (a, b) = (self.ln_chance(MOST, k, self.p), self.ln_chance(MOST, k, self.q));
                a.exp() * (a - b)
            })
            .sum();
        // A test turns n copies into one yes or no, so its relative entropy is at most n·D.
        let beyond = (1..=MOST)
            .map(|n| {
                let (e, fooled) = (self.miss, (-self.evidence[n]).exp());
                let told = (1.0 - e) * ((1.0 - e).ln() + self.evidence[n]) + e * (e.ln() - (-fooled).ln_1p());
                told - n as f64 * d
            })
            .fold(0.0, f64::max);
        // Strassen: the rate misses D by z·√(V/n), and by terms of order ln(n)/n that stay below this bound.
        let n = MOST as f64;
        let spread = (self.p * (1.0 - self.p) / n).sqrt() * (self.p * (1.0 - self.q) / (self.q * (1.0 - self.p))).ln();
        let z = quantile(self.miss);
        let off = (self.evidence[MOST] / n - d - z * spread).abs();
        vec![
            proved(
                "300 copies hold 300 times as much as one",
                "qRelativeEnt_additive",
                (many / (n * d) - 1.0).abs(),
                1e-10,
            ),
            proved("No test finds more than the copies hold", "sandwichedRenyiEntropy_DPI", beyond, 1e-10),
            standard("After 300 copies the rate is where Strassen's formula puts it", off, n.ln() / n),
        ]
    }
}

/// The point below which a normal distribution has the share `e`, by halving.
fn quantile(e: f64) -> f64 {
    let (mut lo, mut hi) = (-9.0, 9.0);
    for _ in 0..60 {
        let mid: f64 = 0.5 * (lo + hi);
        // Simpson's rule from 0 to mid.
        let h = mid / 200.0;
        let bell = |x: f64| (-0.5 * x * x).exp() / std::f64::consts::TAU.sqrt();
        let inner: f64 = (1..200).map(|i| if i % 2 == 1 { 4.0 } else { 2.0 } * bell(h * f64::from(i))).sum::<f64>()
            + bell(0.0)
            + bell(mid);
        if 0.5 + inner * h / 3.0 < e { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}
