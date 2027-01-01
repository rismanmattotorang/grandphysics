use crate::integrate::{Track, rk4};
use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "ClassicalMechanics.DampedHarmonicOscillator";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "damped-oscillator",
            title: "Damped oscillator",
            domain: Domain::Mechanics,
            idea: "Friction only ever removes energy, and how fast decides whether the motion still swings.",
            explore: &[
                "Raise γ until the swing disappears. That is critical damping, γ² = 4mk.",
                "Keep raising γ. The return to rest gets slower again.",
                "Set γ to zero and compare with the undamped oscillator.",
            ],
            equation: r"m\ddot{x} + \gamma\dot{x} + kx = 0",
            duration: 12.0,
        },
        vec![
            param("m", "m", "Mass", "kg", [0.2, 4.0, 0.1], 1.0),
            param("k", "k", "Spring constant", "N/m", [0.5, 20.0, 0.5], 4.0),
            param("gamma", "γ", "Damping", "kg/s", [0.0, 12.0, 0.1], 0.5),
            param("x0", "x₀", "Initial position", "m", [0.2, 1.5, 0.05], 1.0),
        ],
        vec![
            defines(&format!("{NS}.EquationOfMotion"), "The integrated equation."),
            defines(&format!("{NS}.discriminant"), "γ² − 4mk picks the regime."),
            checks(&format!("{NS}.energy_antitone"), "Energy never increases."),
            checks(&format!("{NS}.trajectory_eq_of_underdamped"), "Closed form in the underdamped regime."),
        ],
    )
}

struct Damped {
    m: f64,
    k: f64,
    gamma: f64,
    x0: f64,
    track: Track<2>,
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (m, k, gamma, x0) = (p["m"], p["k"], p["gamma"], p["x0"]);
    // The fastest rate in range is γ/m = 60 s⁻¹, well inside RK4 stability.
    let track = rk4([x0, 0.0], 0.005, duration, |_, &[x, v]| [v, -(k * x + gamma * v) / m]);
    Box::new(Damped { m, k, gamma, x0, track })
}

impl Damped {
    fn energy(&self, s: &[f64; 2]) -> f64 {
        0.5 * self.m * s[1] * s[1] + 0.5 * self.k * s[0] * s[0]
    }
    fn discriminant(&self) -> f64 {
        self.gamma * self.gamma - 4.0 * self.m * self.k
    }
    fn regime(&self) -> &'static str {
        match self.discriminant() {
            d if d < -1e-9 => "underdamped",
            d if d > 1e-9 => "overdamped",
            _ => "critically damped",
        }
    }
}

impl Scene for Damped {
    fn frame(&self, t: f64) -> Frame {
        let s = self.track.at(t);
        let (a, end) = (self.x0 * 1.2, self.track.dt * (self.track.states.len() - 1) as f64);
        let decay = self.gamma / (2.0 * self.m);
        let path: Vec<_> = self.track.sampled(600).take_while(|&(u, _)| u <= t).map(|(u, s)| [u, s[0]]).collect();
        let speed = self.track.states.iter().map(|s| s[1].abs()).fold(0.1, f64::max) * 1.2;
        let mut prims = vec![line(vec![[0.0, 0.0], [end, 0.0]], Ink::Faint, 1.0)];
        if self.discriminant() < 0.0 {
            let amp = self.x0 * (1.0 - self.gamma * self.gamma / (4.0 * self.m * self.k)).max(0.02).sqrt().recip();
            for sign in [1.0, -1.0] {
                prims.push(dashed(
                    curve(0.0, end, 120, |u| (sign * amp * (-decay * u).exp()).clamp(-a, a)),
                    Ink::Muted,
                    1.0,
                ));
            }
        }
        prims.push(line(path, Ink::Primary, 2.5));
        prims.push(disc([t.min(end), s[0]], 7.0, Ink::Primary));
        prims.push(label([end * 0.82, a * 0.85], self.regime(), Ink::Text));
        Frame {
            t,
            panels: vec![
                graph("Displacement", [0.0, -a, end, a], ["time (s)", "position (m)"], prims),
                graph(
                    "Phase space",
                    [-a, -speed, a, speed],
                    ["position (m)", "velocity (m/s)"],
                    vec![
                        line(self.track.until(t).iter().step_by(4).copied().collect(), Ink::Secondary, 2.0),
                        disc(s, 6.0, Ink::Primary),
                    ],
                ),
            ],
            readouts: vec![
                readout("Position", s[0], "m"),
                readout("Energy left", 100.0 * self.energy(&s) / self.energy(&self.track.states[0]), "%"),
                readout("Discriminant", self.discriminant(), "kg²/s²"),
                readout("Decay rate", decay, "1/s"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        vec![timeline(
            "Energy",
            "energy (J)",
            vec![series("Total", Ink::Primary, self.track.sampled(240).map(|(t, s)| [t, self.energy(s)]).collect())],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let e0 = self.energy(&self.track.states[0]);
        let rise =
            self.track.states.windows(2).map(|w| (self.energy(&w[1]) - self.energy(&w[0])) / e0).fold(0.0, f64::max);
        let mut out = vec![proved("Energy never increases", &format!("{NS}.energy_antitone"), rise, 1e-9)];
        if self.discriminant() < -1e-6 {
            let (b, w) = (self.gamma / (2.0 * self.m), (-self.discriminant()).sqrt() / (2.0 * self.m));
            let gap = self
                .track
                .sampled(200)
                .map(|(t, s)| ((-b * t).exp() * self.x0 * ((w * t).cos() + b / w * (w * t).sin()) - s[0]).abs())
                .fold(0.0, f64::max);
            out.push(proved(
                "Motion matches the closed form",
                &format!("{NS}.trajectory_eq_of_underdamped"),
                gap,
                1e-6,
            ));
        }
        out
    }
}
