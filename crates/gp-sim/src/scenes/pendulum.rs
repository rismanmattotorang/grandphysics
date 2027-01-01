use crate::integrate::{Track, leapfrog};
use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::TAU;

const NS: &str = "ClassicalMechanics.SimplePendulum";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "simple-pendulum",
            title: "Simple pendulum",
            domain: Domain::Mechanics,
            idea: "A pendulum keeps perfect time only for small swings. Big swings take longer.",
            explore: &[
                "Release from 10° and the two bobs stay together.",
                "Release from 150° and the small-angle bob runs ahead.",
                "Change gravity to 1.6, the value on the Moon.",
            ],
            equation: r"\ddot{\theta} = -\frac{g}{\ell}\sin\theta",
            duration: 15.0,
        },
        vec![
            param("l", "ℓ", "Length", "m", [0.3, 3.0, 0.1], 1.0),
            param("g", "g", "Gravity", "m/s²", [1.0, 25.0, 0.1], 9.8),
            param("theta0", "θ₀", "Release angle", "°", [5.0, 170.0, 1.0], 100.0),
        ],
        vec![
            defines(&format!("{NS}.EquationOfMotion"), "The integrated equation."),
            defines(
                &format!("{NS}.periodFormula"),
                "4√(ℓ/g)·K(sin²(θ₀/2)), evaluated with the arithmetic–geometric mean.",
            ),
            checks(&format!("{NS}.energy_conservation_of_equationOfMotion'"), "Energy is constant along solutions."),
            checks(
                &format!("{NS}.smallAnglePeriod_le_periodFormula"),
                "Large swings never take less time than small ones.",
            ),
        ],
    )
}

struct Pendulum {
    l: f64,
    g: f64,
    theta0: f64,
    track: Track<2>,
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (l, g, theta0) = (p["l"], p["g"], p["theta0"].to_radians());
    let track = leapfrog(theta0, 0.0, 0.001, duration, |q| -g / l * q.sin());
    Box::new(Pendulum { l, g, theta0, track })
}

fn agm(mut a: f64, mut b: f64) -> f64 {
    for _ in 0..40 {
        (a, b) = (0.5 * (a + b), (a * b).sqrt());
    }
    a
}

impl Pendulum {
    fn omega(&self) -> f64 {
        (self.g / self.l).sqrt()
    }
    fn small_period(&self) -> f64 {
        TAU / self.omega()
    }
    /// `K(m) = π / (2·agm(1, √(1−m)))` turns `periodFormula` into `T₀ / agm(1, cos(θ₀/2))`.
    fn period(&self) -> f64 {
        self.small_period() / agm(1.0, (self.theta0 / 2.0).cos())
    }
    fn energy(&self, s: &[f64; 2]) -> f64 {
        0.5 * self.l * self.l * s[1] * s[1] + self.g * self.l * (1.0 - s[0].cos())
    }
    /// Released from rest, the first zero crossing is a quarter period.
    fn measured_period(&self) -> Option<f64> {
        let i = self.track.states.windows(2).position(|w| w[0][0] > 0.0 && w[1][0] <= 0.0)?;
        let (a, b) = (self.track.states[i][0], self.track.states[i + 1][0]);
        Some(4.0 * self.track.dt * (i as f64 + a / (a - b)))
    }
}

impl Scene for Pendulum {
    fn frame(&self, t: f64) -> Frame {
        let s = self.track.at(t);
        let bob = |th: f64| [self.l * th.sin(), -self.l * th.cos()];
        let small = self.theta0 * (self.omega() * t).cos();
        let r = self.l * 1.25;
        let speed = self.track.states.iter().map(|s| s[1].abs()).fold(0.1, f64::max) * 1.15;
        let amp = self.theta0 * 1.1;
        let trail: Vec<_> = self.track.until(t).iter().rev().take(700).step_by(10).map(|s| bob(s[0])).collect();
        Frame {
            t,
            panels: vec![
                stage(
                    "Pendulum",
                    [-r, -r, r, r],
                    vec![
                        line(vec![[-0.3 * r, 0.0], [0.3 * r, 0.0]], Ink::Muted, 3.0),
                        line(vec![[0.0, 0.0], bob(small)], Ink::Faint, 1.5),
                        disc(bob(small), 9.0, Ink::Muted),
                        line(trail, Ink::Secondary, 2.0),
                        line(vec![[0.0, 0.0], bob(s[0])], Ink::Text, 2.0),
                        disc(bob(s[0]), 15.0, Ink::Primary),
                        label([0.0, 0.14 * r], "grey: small-angle approximation", Ink::Muted),
                    ],
                ),
                graph(
                    "Phase space",
                    [-amp, -speed, amp, speed],
                    ["angle (rad)", "angular velocity (rad/s)"],
                    vec![
                        line(self.track.until(t).iter().step_by(10).copied().collect(), Ink::Secondary, 2.0),
                        disc(s, 6.0, Ink::Primary),
                    ],
                ),
            ],
            readouts: vec![
                readout("Angle", s[0].to_degrees(), "°"),
                readout("True period", self.period(), "s"),
                readout("Small-angle period", self.small_period(), "s"),
                readout("Energy per mass", self.energy(&s), "J/kg"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let w = self.omega();
        vec![
            timeline(
                "Angle",
                "angle (°)",
                vec![
                    series(
                        "Pendulum",
                        Ink::Primary,
                        self.track.sampled(300).map(|(t, s)| [t, s[0].to_degrees()]).collect(),
                    ),
                    series(
                        "Small-angle",
                        Ink::Muted,
                        self.track.sampled(300).map(|(t, _)| [t, (self.theta0 * (w * t).cos()).to_degrees()]).collect(),
                    ),
                ],
            ),
            chart(
                "Period against release angle",
                "release angle (°)",
                "period (s)",
                vec![
                    series(
                        "periodFormula",
                        Ink::Secondary,
                        curve(1.0, 170.0, 120, |d| self.small_period() / agm(1.0, (d.to_radians() / 2.0).cos())),
                    ),
                    series("Small-angle", Ink::Muted, curve(1.0, 170.0, 2, |_| self.small_period())),
                ],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let mut out = vec![
            proved(
                "Energy is conserved",
                &format!("{NS}.energy_conservation_of_equationOfMotion'"),
                self.track.drift(|s| self.energy(s)),
                1e-4,
            ),
            proved(
                "Large swings are never faster",
                &format!("{NS}.smallAnglePeriod_le_periodFormula"),
                (self.small_period() - self.period()).max(0.0),
                0.0,
            ),
        ];
        if let Some(measured) = self.measured_period() {
            // PhysLib defines this period but lists the identification as open.
            out.push(standard(
                "Measured period equals periodFormula (open TODO in PhysLib)",
                (measured / self.period() - 1.0).abs(),
                1e-4,
            ));
        }
        out
    }
}
