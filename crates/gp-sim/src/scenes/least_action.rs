use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::PI;

const NS: &str = "ClassicalMechanics.LagrangianSystem";
/// Time of flight in seconds.
const T: f64 = 3.0;
/// Intervals of Simpson's rule. Its error falls with N⁻⁴ and stays below 1e-9 for the fastest wiggle.
const N: usize = 4000;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "least-action",
            title: "The path that a throw takes",
            domain: Domain::Mechanics,
            idea: "Give every path between two moments a number, the action. Nature takes the one where a small change does not count.",
            explore: &[
                "Bend the path up, then down. The action grows either way.",
                "Set the bend to zero and look at the curve of the action. You are at its lowest point, where it is flat.",
                "Put more waves into the bend. Fast wiggles cost much more.",
            ],
            equation: r"S[y] = \int_0^T \left(\tfrac12 m\dot y^2 - m g y\right) dt, \qquad \delta S = 0",
            duration: T,
        },
        vec![
            param("bend", "b", "Bend of the path", "m", [-3.0, 3.0, 0.1], 1.5),
            param("waves", "k", "Half waves in the bend", "", [1.0, 4.0, 1.0], 1.0),
            param("g", "g", "Gravity", "m/s²", [0.0, 12.0, 0.1], 9.8),
        ],
        vec![
            defines(&format!("{NS}.action"), "The Lagrangian added up over the time of flight."),
            defines(&format!("{NS}.IsCriticalPoint"), "Small changes between fixed ends leave the action alone."),
            checks(
                &format!("{NS}.isCriticalPoint_iff_eulerLagrange"),
                "Exactly the paths that obey the equation of motion.",
            ),
            defines("HasVarGradientAt", "The gradient of a number that depends on a whole function."),
            checks("ClassicalMechanics.euler_lagrange_varGradient", "For the action it is the equation of motion."),
        ],
    )
}

/// A ball of 1 kg that leaves the ground at 0 and is back at `T`.
struct Throw {
    bend: f64,
    waves: f64,
    g: f64,
    /// Action of the real path and of the bent one.
    actions: [f64; 2],
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let mut throw = Throw { bend: p["bend"], waves: p["waves"], g: p["g"], actions: [0.0; 2] };
    throw.actions = [throw.action(0.0), throw.action(throw.bend)];
    Box::new(throw)
}

impl Throw {
    /// Height and speed at `t` on the path with the bend `b`.
    fn path(&self, b: f64, t: f64) -> [f64; 2] {
        let w = self.waves * PI / T;
        let (s, c) = (w * t).sin_cos();
        [0.5 * self.g * t * (T - t) + b * s, self.g * (0.5 * T - t) + b * w * c]
    }

    /// Simpson's rule for the action.
    fn action(&self, b: f64) -> f64 {
        let h = T / N as f64;
        let sum: f64 = (0..=N)
            .map(|i| {
                let [y, v] = self.path(b, h * i as f64);
                let weight = if i == 0 || i == N {
                    1.0
                } else if i % 2 == 1 {
                    4.0
                } else {
                    2.0
                };
                weight * (0.5 * v * v - self.g * y)
            })
            .sum();
        sum * h / 3.0
    }

    /// What the bend adds: the potential is linear, so only its kinetic energy is left.
    fn extra(&self, b: f64) -> f64 {
        0.25 * T * (b * self.waves * PI / T).powi(2)
    }
}

impl Scene for Throw {
    fn frame(&self, t: f64) -> Frame {
        let t = t.clamp(0.0, T);
        let over = |b: f64| curve(0.0, T, 120, |u| self.path(b, u)[0]);
        let top = 0.125 * self.g * T * T + 4.0;
        let mut prims = vec![line(vec![[0.0, 0.0], [T, 0.0]], Ink::Muted, 1.5)];
        for b in [-3.0, -2.0, -1.0, 1.0, 2.0, 3.0] {
            prims.push(line(over(b), Ink::Faint, 1.0));
        }
        let (real, bent) = (self.path(0.0, t)[0], self.path(self.bend, t)[0]);
        prims.extend([
            line(over(0.0), Ink::Primary, 2.5),
            dashed(over(self.bend), Ink::Secondary, 2.0),
            disc([t, bent], 6.0, Ink::Secondary),
            disc([t, real], 8.0, Ink::Primary),
        ]);
        let most = 1.1 * self.extra(3.0);
        let bowl = vec![
            line(vec![[-3.0, 0.0], [3.0, 0.0]], Ink::Faint, 1.0),
            line(curve(-3.0, 3.0, 120, |b| self.extra(b)), Ink::Muted, 2.0),
            disc([0.0, 0.0], 6.0, Ink::Primary),
            disc([self.bend, self.extra(self.bend)], 7.0, Ink::Secondary),
        ];
        Frame {
            t,
            panels: vec![
                graph("The real throw and a bent one", [-0.1, -4.0, T + 0.1, top], ["time (s)", "height (m)"], prims),
                graph(
                    "Action above that of the real throw",
                    [-3.2, -0.08 * most, 3.2, most],
                    ["bend (m)", "extra action (J·s)"],
                    bowl,
                ),
            ],
            readouts: vec![
                readout("Action of the real throw", self.actions[0], "J·s"),
                readout("Action of the bent path", self.actions[1], "J·s"),
                readout("Extra action", self.extra(self.bend), "J·s"),
                readout("Distance between the two", (bent - real).abs(), "m"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let energy = |b: f64, k: usize| {
            curve(0.0, T, 120, |t| {
                let [y, v] = self.path(b, t);
                [0.5 * v * v, self.g * y][k]
            })
        };
        vec![timeline(
            "Energy of motion minus energy of height is what adds up",
            "J",
            vec![
                series("Motion, real", Ink::Primary, energy(0.0, 0)),
                series("Height, real", Ink::Tertiary, energy(0.0, 1)),
                series("Motion, bent", Ink::Secondary, energy(self.bend, 0)),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // The action is a parabola in the bend, so a central difference has no error of its own.
        let slope = (self.action(0.5) - self.action(-0.5)).abs();
        // The equation of motion on the real path, from second differences of the height.
        let h = 1e-3;
        let motion = (1..60)
            .map(|i| {
                let t = T * f64::from(i) / 60.0;
                let y = |u: f64| self.path(0.0, u)[0];
                ((y(t + h) - 2.0 * y(t) + y(t - h)) / (h * h) + self.g).abs()
            })
            .fold(0.0, f64::max);
        let least = [-3.0, -1.0, -0.1, 0.1, 1.0, 3.0, self.bend]
            .iter()
            .map(|b| self.actions[0] - self.action(*b))
            .fold(0.0, f64::max);
        let added = (self.actions[1] - self.actions[0] - self.extra(self.bend)).abs();
        vec![
            proved(
                "A small bend of the real path leaves the action alone",
                &format!("{NS}.isCriticalPoint_iff_eulerLagrange"),
                slope,
                1e-9,
            ),
            proved(
                "The real path obeys the equation of motion",
                "ClassicalMechanics.euler_lagrange_varGradient",
                motion,
                1e-7,
            ),
            standard("No bent path has less action", least, 1e-10),
            standard("The bend adds only its own energy of motion", added, 1e-8),
        ]
    }
}
