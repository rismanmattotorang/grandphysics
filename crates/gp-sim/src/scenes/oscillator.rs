use crate::integrate::{Track, euler, leapfrog};
use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "ClassicalMechanics.HarmonicOscillator";

pub fn spec() -> SceneSpec {
    spec_of(About {
        id: "harmonic-oscillator",
        title: "Harmonic oscillator",
        domain: Domain::Mechanics,
        idea: "Energy sloshes between motion and spring, and the total never changes.",
        explore: &[
            "Double the mass. The period grows by √2, not 2.",
            "Switch the integrator to explicit Euler and watch the phase-space circle spiral out.",
            "Set the initial velocity to zero. The motion starts at a turning point.",
        ],
        equation: r"m\ddot{x} = -kx",
        duration: 12.0,
    })
}

fn spec_of(a: About) -> SceneSpec {
    crate::sketch::spec(
        a,
        vec![
            param("m", "m", "Mass", "kg", [0.2, 4.0, 0.1], 1.0),
            param("k", "k", "Spring constant", "N/m", [0.5, 20.0, 0.5], 4.0),
            param("x0", "x₀", "Initial position", "m", [-1.5, 1.5, 0.05], 1.0),
            param("v0", "v₀", "Initial velocity", "m/s", [-3.0, 3.0, 0.1], 0.0),
            choice("method", "Integrator", &["Exact solution", "Leapfrog", "Explicit Euler"]),
        ],
        vec![
            defines(&format!("{NS}.InitialConditions.trajectory"), "The plotted motion is this function."),
            defines(&format!("{NS}.ω"), "Angular frequency √(k/m)."),
            checks(&format!("{NS}.trajectory_energy"), "The energy equals its initial value at all times."),
            checks(&format!("{NS}.trajectory_periodic"), "The motion repeats after 2π/ω."),
        ],
    )
}

struct Oscillator {
    m: f64,
    k: f64,
    omega: f64,
    method: usize,
    track: Track<2>,
    exact: Track<2>,
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (m, k, x0, v0) = (p["m"], p["k"], p["x0"], p["v0"]);
    let omega = (k / m).sqrt();
    let dt = 0.01;
    let n = (duration / dt).ceil() as usize;
    let exact = Track {
        dt,
        states: (0..=n)
            .map(|i| {
                let (s, c) = (omega * i as f64 * dt).sin_cos();
                [x0 * c + v0 / omega * s, v0 * c - x0 * omega * s]
            })
            .collect(),
    };
    let method = p["method"] as usize;
    let track = match method {
        1 => leapfrog(x0, v0, dt, duration, |x| -k / m * x),
        2 => euler(x0, v0, dt, duration, |x| -k / m * x),
        _ => exact.clone(),
    };
    Box::new(Oscillator { m, k, omega, method, track, exact })
}

impl Oscillator {
    fn kinetic(&self, s: &[f64; 2]) -> f64 {
        0.5 * self.m * s[1] * s[1]
    }
    fn potential(&self, s: &[f64; 2]) -> f64 {
        0.5 * self.k * s[0] * s[0]
    }
    fn energy(&self, s: &[f64; 2]) -> f64 {
        self.kinetic(s) + self.potential(s)
    }
}

impl Scene for Oscillator {
    fn frame(&self, t: f64) -> Frame {
        let s = self.track.at(t);
        let [x, v] = s;
        let reach = self.track.states.iter().map(|s| s[0].abs()).fold(0.3, f64::max) * 1.25;
        let speed = self.track.states.iter().map(|s| s[1].abs()).fold(0.3, f64::max) * 1.25;
        let wall = -reach * 1.9;
        let force = -self.k * x;
        let fmax = (self.k * reach).max(1e-9);
        let trail: Vec<_> = self.track.until(t).iter().step_by(2).copied().collect();
        Frame {
            t,
            panels: vec![
                stage(
                    "Mass on a spring",
                    [wall - 0.1 * reach, -reach, reach * 1.3, reach],
                    vec![
                        line(vec![[wall, -0.45 * reach], [wall, 0.45 * reach]], Ink::Muted, 4.0),
                        line(vec![[wall, -0.24 * reach], [reach * 1.25, -0.24 * reach]], Ink::Faint, 1.0),
                        dashed(vec![[0.0, -0.45 * reach], [0.0, 0.45 * reach]], Ink::Faint, 1.0),
                        spring([wall, 0.0], [x, 0.0], 11, 0.11 * reach, Ink::Muted),
                        disc([x, 0.0], 20.0, Ink::Primary),
                        arrow([x, 0.42 * reach], [x + 0.9 * reach * force / fmax, 0.42 * reach], Ink::Warm),
                        label([x, 0.58 * reach], "force", Ink::Warm),
                    ],
                ),
                graph(
                    "Phase space",
                    [-reach, -speed, reach, speed],
                    ["position (m)", "velocity (m/s)"],
                    vec![line(trail, Ink::Secondary, 2.0), disc([x, v], 6.0, Ink::Primary)],
                ),
            ],
            readouts: vec![
                readout("Position", x, "m"),
                readout("Velocity", v, "m/s"),
                readout("Total energy", self.energy(&s), "J"),
                readout("Period", std::f64::consts::TAU / self.omega, "s"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pick = |f: &dyn Fn(&[f64; 2]) -> f64| self.track.sampled(240).map(|(t, s)| [t, f(s)]).collect();
        vec![timeline(
            "Energy",
            "energy (J)",
            vec![
                series("Kinetic", Ink::Secondary, pick(&|s| self.kinetic(s))),
                series("Potential", Ink::Warm, pick(&|s| self.potential(s))),
                series("Total", Ink::Primary, pick(&|s| self.energy(s))),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Euler is expected to fail the law; that is the lesson. Its bound is
        // the proved growth factor (1 + (ωh)²) per step instead.
        let h = self.track.dt * self.omega;
        let steps = self.track.states.len() as f64;
        let drift = self.track.drift(|s| self.energy(s));
        let mut out = Vec::new();
        if self.method == 2 {
            let growth = (steps * (h * h).ln_1p()).exp_m1();
            out.push(standard("Euler energy growth stays at the proved rate", drift, growth * 1.001 + 1e-9));
        } else {
            let tol = if self.method == 1 { h * h } else { 1e-12 };
            out.push(proved("Energy is conserved", &format!("{NS}.trajectory_energy"), drift, tol));
        }
        let period = std::f64::consts::TAU / self.omega;
        let end = self.exact.dt * (self.exact.states.len() - 1) as f64;
        if self.method == 0 && period < end {
            let scale = self.exact.states.iter().map(|s| s[0].abs()).fold(1e-9, f64::max);
            let gap = (0..50)
                .map(|i| f64::from(i) / 50.0 * (end - period))
                .map(|t| (self.exact.at(t)[0] - self.exact.at(t + period)[0]).abs() / scale)
                .fold(0.0, f64::max);
            out.push(proved("The motion is periodic", &format!("{NS}.trajectory_periodic"), gap, h * h));
        }
        out
    }
}
