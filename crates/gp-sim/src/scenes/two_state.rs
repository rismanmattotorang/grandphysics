use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "CanonicalEnsemble.twoState";
const COUNT: usize = 400;
const RATE: f64 = 30.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "two-state",
            title: "Two-state system",
            domain: Domain::Thermal,
            idea: "Heat never fills the upper level past half. Most energy goes in where the gap matches the temperature.",
            explore: &[
                "Cool it down. Everyone falls to the lower level, and the entropy goes to zero.",
                "Heat it as far as you can. The two levels approach half and half, and no further.",
                "Find the temperature with the largest heat capacity. It is near 0.42 times the gap.",
            ],
            equation: r"p_1 = \tfrac12\left(1-\tanh\frac{\Delta}{2k_BT}\right)",
            duration: 20.0,
        },
        vec![
            param("gap", "Δ", "Energy gap", "", [0.2, 3.0, 0.1], 1.0),
            param("temp", "T", "Temperature", "", [0.1, 4.0, 0.05], 0.6),
        ],
        vec![
            defines(NS, "Two energies, here 0 and Δ, in units with k_B = 1."),
            checks(&format!("{NS}_probability_snd"), "The chance to be in the upper level."),
            checks(&format!("{NS}_heatCapacity_eq"), "The Schottky peak."),
            checks(&format!("{NS}_entropy_eq"), "The entropy in closed form."),
        ],
    )
}

struct TwoState {
    gap: f64,
    temp: f64,
    /// Which members are in the upper level after each step.
    steps: Vec<Vec<bool>>,
}

fn upper(gap: f64, temp: f64) -> f64 {
    0.5 * (1.0 - (gap / (2.0 * temp)).tanh())
}

fn capacity(gap: f64, temp: f64) -> f64 {
    let x = gap / (2.0 * temp);
    (x / x.cosh()).powi(2)
}

fn entropy(gap: f64, temp: f64) -> f64 {
    let x = gap / (2.0 * temp);
    // ln(2 cosh x), written so that large x does not overflow.
    x + (-2.0 * x).exp().ln_1p() - x * x.tanh()
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (gap, temp) = (p["gap"], p["temp"]);
    let up = upper(gap, temp);
    let mut rng = Rng(11);
    let mut state: Vec<bool> = (0..COUNT).map(|_| rng.unit() < up).collect();
    let steps = (0..=(duration * RATE) as usize)
        .map(|_| {
            // Heat bath: a few members forget their level and draw a new one.
            for s in &mut state {
                if rng.unit() < 0.04 {
                    *s = rng.unit() < up;
                }
            }
            state.clone()
        })
        .collect();
    Box::new(TwoState { gap, temp, steps })
}

impl TwoState {
    fn at(&self, t: f64) -> &[bool] {
        &self.steps[((t * RATE) as usize).min(self.steps.len() - 1)]
    }
    fn share(s: &[bool]) -> f64 {
        s.iter().filter(|u| **u).count() as f64 / s.len() as f64
    }
}

impl Scene for TwoState {
    fn frame(&self, t: f64) -> Frame {
        let state = self.at(t);
        let (mut low, mut high) = (vec![], vec![]);
        for (i, up) in state.iter().enumerate() {
            let (col, row) = ((i % 40) as f64, (i / 40) as f64);
            let at = [0.1 * col - 1.95, 0.065 * row];
            if *up { high.push([at[0], at[1] + 1.0]) } else { low.push(at) }
        }
        let share = Self::share(state);
        let want = upper(self.gap, self.temp);
        let bar = |y: f64, w: f64, ink| gp_scene::Prim::Area {
            pts: vec![[2.25, y], [2.25 + w, y], [2.25 + w, y + 0.5], [2.25, y + 0.5]],
            ink,
            alpha: 0.85,
        };
        let mark = |y: f64, w: f64| line(vec![[2.25 + w, y - 0.08], [2.25 + w, y + 0.58]], Ink::Text, 2.0);
        let prims = vec![
            line(vec![[-2.05, -0.1], [2.05, -0.1]], Ink::Muted, 1.5),
            line(vec![[-2.05, 0.9], [2.05, 0.9]], Ink::Muted, 1.5),
            dots_(low, Ink::Primary),
            dots_(high, Ink::Secondary),
            bar(0.0, 1.5 * (1.0 - share), Ink::Primary),
            bar(1.0, 1.5 * share, Ink::Secondary),
            mark(0.0, 1.5 * (1.0 - want)),
            mark(1.0, 1.5 * want),
            label([-1.55, 1.8], format!("energy {}", self.gap), Ink::Muted),
            label([-1.6, 0.76], "energy 0", Ink::Muted),
        ];
        Frame {
            t,
            panels: vec![stage("400 members, two levels. The lines mark the theorem.", [-2.3, -0.4, 4.0, 2.1], prims)],
            readouts: vec![
                readout("Upper level, sampled", 100.0 * share, "%"),
                readout("Upper level, theorem", 100.0 * want, "%"),
                readout("Mean energy", self.gap * want, ""),
                readout("Entropy", entropy(self.gap, self.temp), "k_B"),
                readout("Heat capacity", capacity(self.gap, self.temp), "k_B"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn(f64) -> f64| curve(0.05, 4.0, 160, f);
        let now = |f: f64| vec![[self.temp, 0.0], [self.temp, f]];
        let c = capacity(self.gap, self.temp);
        vec![
            timeline(
                "Share in the upper level",
                "share",
                vec![series(
                    "Sampled",
                    Ink::Secondary,
                    self.steps.iter().enumerate().step_by(3).map(|(i, s)| [i as f64 / RATE, Self::share(s)]).collect(),
                )],
            ),
            chart(
                "Against temperature",
                "temperature",
                "units of k_B",
                vec![
                    series("Heat capacity", Ink::Primary, over(&|t| capacity(self.gap, t))),
                    series("Entropy", Ink::Tertiary, over(&|t| entropy(self.gap, t))),
                    series("Now", Ink::Muted, now(c.max(entropy(self.gap, self.temp)))),
                ],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let (gap, temp) = (self.gap, self.temp);
        let weight = (-gap / temp).exp();
        let p = weight / (1.0 + weight);
        let boltzmann = (upper(gap, temp) - p).abs();
        let h = 1e-4 * temp;
        let slope = gap * (upper(gap, temp + h) - upper(gap, temp - h)) / (2.0 * h);
        let shannon = -[p, 1.0 - p].iter().filter(|p| **p > 0.0).map(|p| p * p.ln()).sum::<f64>();
        let mean = self.steps.iter().map(|s| Self::share(s)).sum::<f64>() / self.steps.len() as f64;
        // Renewal at rate 0.04 leaves one independent sample in about 49 steps.
        let independent = (COUNT * self.steps.len()) as f64 / 49.0;
        let sigma = (p * (1.0 - p) / independent).sqrt().max(1.0 / independent);
        vec![
            proved("Boltzmann weights give the tanh formula", &format!("{NS}_probability_snd"), boltzmann, 1e-14),
            proved(
                "Heat capacity is the slope of the energy",
                &format!("{NS}_heatCapacity_eq"),
                (slope - capacity(gap, temp)).abs(),
                1e-6,
            ),
            proved(
                "Entropy equals the Shannon entropy",
                &format!("{NS}_entropy_eq"),
                (shannon - entropy(gap, temp)).abs(),
                1e-13,
            ),
            standard("The sample agrees within 4 standard errors", (mean - p).abs() / sigma, 4.0),
        ]
    }
}

fn dots_(pts: Vec<[f64; 2]>, ink: Ink) -> gp_scene::Prim {
    gp_scene::Prim::Dots { pts, r: 2.6, ink }
}
