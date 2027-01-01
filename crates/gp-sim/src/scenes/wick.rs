use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "QFT.Wick";
const RUNS: usize = 6000;
const LAST: f64 = 12.0;
/// Points on each half of a drawn path.
const FINE: usize = 40;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "wick-pairings",
            title: "Four points, three pairings",
            domain: Domain::Particles,
            idea: "Measure a free field at four times. All you need to know is how each pair of points is linked.",
            explore: &[
                "Watch the average. It wanders at first and then settles on the sum of the three pairings.",
                "Pull the pairs apart. Only the pairing of neighbours is left, and the pairs forget each other.",
                "Make the field heavy. Every link gets weak, and the average goes to zero.",
            ],
            equation: r"\begin{aligned}\langle\phi_1\phi_2\phi_3\phi_4\rangle ={}& G_{12}G_{34} + G_{13}G_{24}\\ &{}+ G_{14}G_{23}\end{aligned}",
            duration: LAST,
        },
        vec![
            param("m", "m", "Mass of the field", "", [0.1, 2.0, 0.05], 0.4),
            param("near", "a", "Time within a pair", "", [0.1, 2.0, 0.05], 0.8),
            param("gap", "b", "Time between the pairs", "", [0.1, 3.0, 0.05], 1.2),
        ],
        vec![
            defines(&format!("{NS}.pairings"), "Every way to join points two by two."),
            defines(&format!("{NS}.Vacuum.twoPoint"), "The link G between two points."),
            checks(
                &format!("{NS}.Vacuum.fourPoint"),
                "Four points are the sum of three pairings. For bosons every sign is +.",
            ),
            checks(&format!("{NS}.Vacuum.timeOrder_eq_sum"), "The same for any number of points."),
        ],
    )
}

/// The field at a single place, in imaginary time. Its vacuum is a random path with ⟨φ(s)φ(t)⟩ = e^(−m·|s − t|).
struct Wick {
    m: f64,
    times: [f64; 4],
    /// Some whole paths to draw.
    paths: Vec<Vec<[f64; 2]>>,
    /// Running average of the product of the four values.
    mean: Vec<f64>,
    /// Standard error of the last average.
    error: f64,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let (m, a, b) = (p["m"], p["near"], p["gap"]);
    let times = [0.0, a, a + b, 2.0 * a + b];
    let mut rng = Rng(61);
    // The exact step of the process over a time `dt`.
    let step = |x: f64, dt: f64, xi: f64| {
        let keep = (-m * dt).exp();
        keep * x + (1.0 - keep * keep).sqrt() * xi
    };
    let (mut sum, mut square, mut mean) = (0.0, 0.0, Vec::with_capacity(RUNS));
    for k in 1..=RUNS {
        let mut x = rng.normal();
        let mut product = x;
        for i in 1..4 {
            x = step(x, times[i] - times[i - 1], rng.normal());
            product *= x;
        }
        sum += product;
        square += product * product;
        mean.push(sum / k as f64);
    }
    let n = RUNS as f64;
    let error = ((square / n - (sum / n).powi(2)) / n).sqrt();
    let end = times[3];
    let paths = (0..36)
        .map(|_| {
            let dt = 1.2 * end / (2 * FINE) as f64;
            let mut x = rng.normal();
            (0..=2 * FINE)
                .map(|i| {
                    if i > 0 {
                        x = step(x, dt, rng.normal());
                    }
                    [-0.1 * end + i as f64 * dt, x]
                })
                .collect()
        })
        .collect();
    Box::new(Wick { m, times, paths, mean, error })
}

/// The three pairings, in the order of the theorem.
const PAIRINGS: [[[usize; 2]; 2]; 3] = [[[0, 1], [2, 3]], [[0, 2], [1, 3]], [[0, 3], [1, 2]]];

impl Wick {
    fn link(&self, i: usize, j: usize) -> f64 {
        (-self.m * (self.times[i] - self.times[j]).abs()).exp()
    }
    fn pairing(&self, k: usize) -> f64 {
        PAIRINGS[k].iter().map(|[i, j]| self.link(*i, *j)).product()
    }
    fn total(&self) -> f64 {
        (0..3).map(|k| self.pairing(k)).sum()
    }
}

impl Scene for Wick {
    fn frame(&self, t: f64) -> Frame {
        let end = self.times[3];
        let at = |y: f64| y * 3.2;
        // One path at a time, over a few older ones.
        let k = (t * 3.0) as usize % self.paths.len();
        let (x0, x1) = (-0.1 * end, 1.1 * end);
        let mut field = vec![line(vec![[x0, 0.0], [x1, 0.0]], Ink::Faint, 1.0)];
        for back in (1..=3).rev().filter(|b| *b <= k) {
            field.push(line(self.paths[k - back].clone(), Ink::Faint, 1.5));
        }
        field.push(line(self.paths[k].clone(), Ink::Primary, 2.0));
        for (i, x) in self.times.iter().enumerate() {
            let p = &self.paths[k];
            let f = (x - p[0][0]) / (p[1][0] - p[0][0]);
            let j = (f as usize).min(p.len() - 2);
            let y = p[j][1] + (f - j as f64) * (p[j + 1][1] - p[j][1]);
            field.push(dashed(vec![[*x, -at(1.0)], [*x, at(1.0)]], Ink::Muted, 1.0));
            field.push(disc([*x, y], 5.0, Ink::Secondary));
            field.push(label([*x, at(1.06)], format!("{}", i + 1), Ink::Text));
        }
        // Each pairing as arcs over the four points. The width shows the strength of a link.
        let inks = [Ink::Primary, Ink::Secondary, Ink::Warm];
        let mut arcs = vec![];
        for (k, pairs) in PAIRINGS.iter().enumerate() {
            let y = 2.0 * (2 - k) as f64;
            for [i, j] in pairs {
                let (a, b) = (*i as f64, *j as f64);
                let (c, r) = (0.5 * (a + b), 0.5 * (b - a));
                let arc = curve(0.0, std::f64::consts::PI, 40, |u| u).into_iter().map(|u| {
                    let (s, co) = u[0].sin_cos();
                    [c - r * co, y + 0.75 * r * s]
                });
                arcs.push(line(arc.collect(), inks[k], 1.0 + 6.0 * self.link(*i, *j)));
            }
            for i in 0..4 {
                arcs.push(disc([f64::from(i), y], 4.0, Ink::Text));
            }
            arcs.push(label([4.0, y + 0.2], format!("{:.3}", self.pairing(k)), Ink::Text));
        }
        let n = 1 + ((t / LAST * RUNS as f64) as usize).min(RUNS - 1);
        Frame {
            t,
            panels: vec![
                graph(
                    "The field, one vacuum path after another",
                    [x0, -at(1.0), x1, at(1.2)],
                    ["imaginary time", "field"],
                    field,
                ),
                stage("All ways to join the points, and their weight", [-0.5, -0.5, 4.5, 5.4], arcs),
            ],
            readouts: vec![
                readout("Sum of the pairings", self.total(), ""),
                readout("Average so far", self.mean[n - 1], ""),
                readout("Paths measured", n as f64, ""),
                readout("Share of neighbours", 100.0 * self.pairing(0) / self.total(), "%"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let sampled = (1..=300).map(|i| i * RUNS / 300).map(|n| [LAST * n as f64 / RUNS as f64, self.mean[n - 1]]);
        vec![timeline(
            "Average of the four values multiplied",
            "average",
            vec![
                series("Measured", Ink::Primary, sampled.collect()),
                series("Sum of the pairings", Ink::Secondary, vec![[0.0, self.total()], [LAST, self.total()]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // The same number without pairings: the field as ladder operators, x|n⟩ = √n|n−1⟩ + √(n+1)|n+1⟩,
        // with each level n fading as e^(−m·n·Δt) between two measurements. Four steps reach level 2 at most
        // on the way back to the vacuum, so five levels are exact.
        let mut state = [1.0, 0.0, 0.0, 0.0, 0.0];
        for i in 0..4 {
            if i > 0 {
                let dt = self.times[i] - self.times[i - 1];
                state = std::array::from_fn(|n| state[n] * (-self.m * n as f64 * dt).exp());
            }
            let old = state;
            state = std::array::from_fn(|n| {
                let up = if n > 0 { (n as f64).sqrt() * old[n - 1] } else { 0.0 };
                up + old.get(n + 1).map_or(0.0, |x| (n as f64 + 1.0).sqrt() * x)
            });
        }
        vec![
            proved(
                "Ladder operators give the sum of three pairings",
                &format!("{NS}.Vacuum.fourPoint"),
                (state[0] - self.total()).abs(),
                1e-13,
            ),
            standard(
                "The paths agree within 4 standard errors",
                (self.mean[RUNS - 1] - self.total()).abs() / self.error,
                4.0,
            ),
        ]
    }
}
