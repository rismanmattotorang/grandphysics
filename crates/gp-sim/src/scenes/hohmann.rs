use crate::{Scene, integrate::rk4, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::PI;

const NS: &str = "ClassicalMechanics.HohmannTransfer";
/// How long the ship waits on the inner orbit.
const WAIT: f64 = 2.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "orbit-transfer",
            title: "Changing orbit",
            domain: Domain::Mechanics,
            idea: "To climb to a higher orbit, a ship speeds up twice and ends up slower than it started.",
            explore: &[
                "Watch the speed. It jumps up at each burn, and is lower at the end than at the start.",
                "Move the outer orbit away. The trip takes much longer, and the burns grow only a little.",
                "Compare the two burns. The first one is larger, although the second happens far out.",
            ],
            equation: r"\Delta v_1 = \sqrt{\frac{\mu}{r_1}}\left(\sqrt{\frac{2r_2}{r_1+r_2}}-1\right)",
            duration: 18.0,
        },
        vec![
            param("r1", "r₁", "Inner orbit", "", [0.8, 1.6, 0.05], 1.0),
            param("r2", "r₂", "Outer orbit", "", [2.0, 4.5, 0.1], 2.8),
            param("mu", "μ", "Pull of the centre", "", [3.0, 10.0, 0.5], 4.0),
        ],
        vec![
            defines(&format!("{NS}.position"), "The coasting path between the two burns."),
            checks(&format!("{NS}.deltaV₁_formula"), "The first change of speed."),
            checks(&format!("{NS}.deltaV₂_formula"), "The second change of speed."),
            checks(&format!("{NS}.vis_viva"), "Speed on the way, from the distance alone."),
            checks(&format!("{NS}.anomaly_transferTime"), "The ship arrives after half an orbit."),
        ],
    )
}

struct Transfer {
    r1: f64,
    r2: f64,
    mu: f64,
    a: f64,
    e: f64,
    /// Time between the burns.
    trip: f64,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let (r1, r2, mu) = (p["r1"], p["r2"], p["mu"]);
    let a = 0.5 * (r1 + r2);
    Box::new(Transfer { r1, r2, mu, a, e: (r2 - r1) / (r2 + r1), trip: PI * (a.powi(3) / mu).sqrt() })
}

impl Transfer {
    fn burns(&self) -> [f64; 2] {
        let sum = self.r1 + self.r2;
        [
            (self.mu / self.r1).sqrt() * ((2.0 * self.r2 / sum).sqrt() - 1.0),
            (self.mu / self.r2).sqrt() * (1.0 - (2.0 * self.r1 / sum).sqrt()),
        ]
    }

    fn circle(&self, r: f64, phase: f64, t: f64) -> [f64; 4] {
        let w = (self.mu / r.powi(3)).sqrt();
        let (s, c) = (phase + w * t).sin_cos();
        [r * c, r * s, -r * w * s, r * w * c]
    }

    /// Position and velocity on the coast, `t` after the first burn at angle 0.
    fn coast(&self, t: f64) -> [f64; 4] {
        let (a, e) = (self.a, self.e);
        let n = (self.mu / a.powi(3)).sqrt();
        let mut u = n * t;
        for _ in 0..30 {
            let step = (u - e * u.sin() - n * t) / (1.0 - e * u.cos());
            u -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        let (s, c) = u.sin_cos();
        let (b, rate) = (a * (1.0 - e * e).sqrt(), n / (1.0 - e * c));
        [a * (c - e), b * s, -a * s * rate, b * c * rate]
    }

    /// The whole flight. The first burn happens at angle 0.
    fn ship(&self, t: f64) -> [f64; 4] {
        if t < WAIT {
            self.circle(self.r1, 0.0, t - WAIT)
        } else if t < WAIT + self.trip {
            self.coast(t - WAIT)
        } else {
            self.circle(self.r2, PI, t - WAIT - self.trip)
        }
    }
}

impl Scene for Transfer {
    fn frame(&self, t: f64) -> Frame {
        let s = self.ship(t);
        let (r, v) = (s[0].hypot(s[1]), s[2].hypot(s[3]));
        let w = 1.12 * self.r2;
        let half = curve(0.0, self.trip, 120, |u| u).iter().map(|p| self.coast(p[0])).map(|q| [q[0], q[1]]).collect();
        let mut prims = vec![
            line(circle([0.0, 0.0], self.r1), Ink::Faint, 1.5),
            line(circle([0.0, 0.0], self.r2), Ink::Faint, 1.5),
            dashed(half, Ink::Muted, 1.5),
            disc([0.0, 0.0], 11.0, Ink::Warm),
        ];
        let from = (t - 4.0).max(0.0);
        prims.push(line(
            curve(from, t.max(from + 1e-6), 120, |u| u).iter().map(|p| self.ship(p[0])).map(|q| [q[0], q[1]]).collect(),
            Ink::Primary,
            2.5,
        ));
        for (at, x, name) in [(WAIT, self.r1, "burn 1"), (WAIT + self.trip, -self.r2, "burn 2")] {
            prims.push(label([x + 0.16 * w, -0.05 * w], name, Ink::Muted));
            let since = t - at;
            if (0.0..0.8).contains(&since) {
                prims.push(line(circle([x, 0.0], 0.05 * w + 0.12 * w * since), Ink::Secondary, 3.0 * (1.0 - since)));
            }
        }
        let k = 0.3 * self.r1 / (self.mu / self.r1).sqrt();
        prims.push(arrow([s[0], s[1]], [s[0] + k * s[2], s[1] + k * s[3]], Ink::Secondary));
        prims.push(disc([s[0], s[1]], 7.0, Ink::Primary));
        let [one, two] = self.burns();
        Frame {
            t,
            panels: vec![stage("Two burns and half an ellipse", [-w, -w, w, w], prims)],
            readouts: vec![
                readout("Speed", v, ""),
                readout("Distance", r, ""),
                readout("First burn", one, ""),
                readout("Second burn", two, ""),
                readout("Both burns", one + two, ""),
                readout("Travel time", self.trip, "s"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn([f64; 4]) -> f64| curve(0.0, 18.0, 300, |t| f(self.ship(t)));
        vec![
            timeline("Speed", "speed", vec![series("Ship", Ink::Secondary, over(&|s| s[2].hypot(s[3])))]),
            timeline("Distance", "distance", vec![series("Ship", Ink::Primary, over(&|s| s[0].hypot(s[1])))]),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let speed = |s: [f64; 4]| s[2].hypot(s[3]);
        // Newton's law alone, from the first burn on. 4,000 steps of fourth order leave an error near 1e-10.
        let start = [self.r1, 0.0, 0.0, (self.mu / self.r1).sqrt() + self.burns()[0]];
        let path = rk4(start, self.trip / 4000.0, self.trip, |_, s| {
            let k = -self.mu / s[0].hypot(s[1]).powi(3);
            [s[2], s[3], k * s[0], k * s[1]]
        });
        let end = path.at(self.trip);
        let arrival = (end[0] + self.r2).hypot(end[1]) / self.r2;
        let second = ((self.mu / self.r2).sqrt() - speed(end) - self.burns()[1]).abs();
        let jump = (speed(self.coast(0.0)) - (self.mu / self.r1).sqrt() - self.burns()[0]).abs();
        let law = (1..40)
            .map(|i| self.coast(self.trip * f64::from(i) / 40.0))
            .map(|s| (speed(s).powi(2) / (self.mu * (2.0 / s[0].hypot(s[1]) - 1.0 / self.a)) - 1.0).abs())
            .fold(0.0, f64::max);
        vec![
            proved("The first burn puts the ship on the ellipse", &format!("{NS}.deltaV₁_formula"), jump, 1e-12),
            proved(
                "Newton's law carries it to the outer orbit in time",
                &format!("{NS}.anomaly_transferTime"),
                arrival,
                1e-8,
            ),
            proved("The second burn makes the orbit a circle", &format!("{NS}.deltaV₂_formula"), second, 1e-8),
            proved("Speed follows from the distance alone", &format!("{NS}.vis_viva"), law, 1e-11),
        ]
    }
}
