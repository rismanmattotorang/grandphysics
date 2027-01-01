use crate::integrate::{Track, rk4};
use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::TAU;

const NS: &str = "StandardModel.HiggsField.Potential";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "higgs",
            title: "Higgs potential",
            domain: Domain::Particles,
            idea: "The rule is the same in every direction, and the field still has to pick one.",
            explore: &[
                "Press restart with another starting direction. The field settles at another point of the same valley.",
                "Make μ² negative. The hill disappears and the field returns to zero.",
                "Remove the friction. The field rolls through the valley and up the other side.",
            ],
            equation: r"V = -\mu^2|\varphi|^2 + \lambda|\varphi|^4",
            duration: 20.0,
        },
        vec![
            param("mu2", "μ²", "Mass parameter", "", [-1.0, 2.0, 0.1], 1.0),
            param("lam", "λ", "Self-coupling", "", [0.3, 1.5, 0.05], 0.5),
            param("angle", "θ", "First push", "°", [0.0, 360.0, 5.0], 40.0),
            param("friction", "γ", "Friction", "", [0.0, 1.0, 0.05], 0.25),
        ],
        vec![
            defines(NS, "Two numbers, μ² and λ."),
            defines(&format!("{NS}.toFun"), "The potential for a given size of the field."),
            checks(&format!("{NS}.complete_square"), "A square plus a constant, so the lowest value is −μ⁴/4λ."),
            checks(&format!("{NS}.isBounded_iff"), "With λ > 0 there is always a lowest value."),
        ],
    )
}

struct Higgs {
    mu2: f64,
    lam: f64,
    friction: f64,
    track: Track<4>,
}

impl Higgs {
    fn v(&self, s: f64) -> f64 {
        -self.mu2 * s + self.lam * s * s
    }
    fn energy(&self, [x, y, u, w]: [f64; 4]) -> f64 {
        0.5 * (u * u + w * w) + self.v(x * x + y * y)
    }
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (mu2, lam, friction) = (p["mu2"], p["lam"], p["friction"]);
    let (s, c) = p["angle"].to_radians().sin_cos();
    // The push is not quite radial, so the field also circles.
    let start = [0.05 * c, 0.05 * s, -0.25 * s, 0.25 * c];
    let track = rk4(start, 0.004, duration, |_, &[x, y, u, w]| {
        let pull = 2.0 * mu2 - 4.0 * lam * (x * x + y * y);
        [u, w, pull * x - friction * u, pull * y - friction * w]
    });
    Box::new(Higgs { mu2, lam, friction, track })
}

const RIM: f64 = 1.75;

impl Scene for Higgs {
    fn frame(&self, t: f64) -> Frame {
        let (yaw, tilt) = (0.35 + 0.08 * t, 0.5);
        let scale = 1.1 / (self.v(RIM * RIM).abs() + self.mu2.max(0.0).powi(2) / (4.0 * self.lam)).max(0.6);
        let lift = |r: f64, a: f64| {
            let z = scale * self.v(r * r);
            project([r * a.cos(), r * a.sin(), z], yaw, tilt)
        };
        let mut prims = vec![];
        for i in 1..=10 {
            let r = RIM * f64::from(i) / 10.0;
            let ring = (0..=72).map(|k| lift(r, TAU * f64::from(k) / 72.0)).collect();
            prims.push(line(ring, if i == 10 { Ink::Muted } else { Ink::Faint }, 1.1));
        }
        for k in 0..24 {
            let a = TAU * f64::from(k) / 24.0;
            prims.push(line((0..=24).map(|i| lift(RIM * f64::from(i) / 24.0, a)).collect(), Ink::Faint, 1.1));
        }
        if self.mu2 > 0.0 {
            let r = (self.mu2 / (2.0 * self.lam)).sqrt();
            prims.push(line((0..=96).map(|k| lift(r, TAU * f64::from(k) / 96.0)).collect(), Ink::Tertiary, 2.4));
        }
        let point = |s: &[f64; 4]| lift(s[0].hypot(s[1]), s[1].atan2(s[0]));
        let past = self.track.until(t);
        prims.push(line(past.iter().step_by(20).map(point).collect(), Ink::Secondary, 2.0));
        let s = self.track.at(t);
        prims.push(disc(point(&s), 10.0, Ink::Primary));
        let size = s[0].hypot(s[1]);
        let low = -self.mu2.max(0.0).powi(2) / (4.0 * self.lam);
        let top = self.v(RIM * RIM).max(0.4);
        let cut = curve(-RIM, RIM, 120, |x| self.v(x * x));
        Frame {
            t,
            panels: vec![
                stage("The potential over the two field directions", [-2.1, -1.5, 2.1, 1.9], prims),
                graph(
                    "A slice through the centre",
                    [-RIM, low - 0.15, RIM, top.min(2.0)],
                    ["size of the field", "potential"],
                    vec![line(cut, Ink::Muted, 2.0), disc([size, self.v(size * size)], 9.0, Ink::Primary)],
                ),
            ],
            readouts: vec![
                readout("Size of the field", size, ""),
                readout("Direction", s[1].atan2(s[0]).to_degrees(), "°"),
                readout("Lowest potential", low, ""),
                readout("Energy", self.energy(s), ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pts = |f: &dyn Fn(&[f64; 4]) -> f64| self.track.sampled(400).map(|(t, s)| [t, f(s)]).collect();
        vec![timeline(
            "Settling down",
            "value",
            vec![
                series("Size of the field", Ink::Primary, pts(&|s| s[0].hypot(s[1]))),
                series("Energy", Ink::Warm, pts(&|s| self.energy(*s))),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let centre = self.mu2 / (2.0 * self.lam);
        let floor = -self.mu2 * self.mu2 / (4.0 * self.lam);
        let (mut square, mut below, mut rise) = (0.0f64, 0.0f64, 0.0f64);
        let mut last = f64::INFINITY;
        for s in &self.track.states {
            let n = s[0] * s[0] + s[1] * s[1];
            square = square.max((self.v(n) - (self.lam * (n - centre).powi(2) + floor)).abs());
            below = below.max(floor - self.v(n));
            let e = self.energy(*s);
            rise = rise.max(e - last);
            last = e;
        }
        let energy = if self.friction > 0.0 {
            standard("Energy never increases", rise, 1e-9)
        } else {
            let e0 = self.energy(self.track.states[0]);
            standard(
                "Energy is conserved",
                self.track.states.iter().map(|s| (self.energy(*s) - e0).abs()).fold(0.0, f64::max),
                1e-7,
            )
        };
        vec![
            proved("The potential is a completed square", &format!("{NS}.complete_square"), square, 1e-12),
            proved(
                "The field never goes below the lowest value",
                &format!("{NS}.isBounded_iff"),
                below.max(0.0),
                1e-12,
            ),
            energy,
        ]
    }
}
