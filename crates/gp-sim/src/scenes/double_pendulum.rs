use crate::integrate::{Track, rk4};
use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "ClassicalMechanics.CoplanarDoublePendulum";
const G: f64 = 9.8;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "double-pendulum",
            title: "Double pendulum",
            domain: Domain::Mechanics,
            idea: "Simple exact rules can still be unpredictable: nearly equal starts end up far apart.",
            explore: &[
                "The grey twin starts a tiny angle away. Count the seconds until they part.",
                "Lower both angles to 20°. The chaos goes away.",
                "Shrink the offset tenfold. You gain only a little more agreement.",
            ],
            equation: r"\frac{d}{dt}\frac{\partial L}{\partial\dot\varphi_i} = \frac{\partial L}{\partial\varphi_i}",
            duration: 20.0,
        },
        vec![
            param("a1", "φ₁", "Upper angle", "°", [0.0, 170.0, 1.0], 120.0),
            param("a2", "φ₂", "Lower angle", "°", [0.0, 170.0, 1.0], 100.0),
            param("m2", "m₂", "Lower mass", "kg", [0.2, 3.0, 0.1], 1.0),
            param("offset", "δ", "Twin offset", "°", [0.001, 1.0, 0.001], 0.05),
        ],
        vec![
            defines(NS, "Two masses, two rigid rods."),
            defines(&format!("{NS}.ConfigurationSpace.toSpace"), "Angles to positions in the plane."),
            checks(&format!("{NS}.ConfigurationSpace.norm_toSpace_fst"), "The upper rod keeps its length."),
            checks(&format!("{NS}.ConfigurationSpace.norm_toSpace_snd_sub_fst"), "The lower rod keeps its length."),
        ],
    )
}

struct Double {
    m2: f64,
    track: Track<4>,
    twin: Track<4>,
}

fn rate(m2: f64, s: &[f64; 4]) -> [f64; 4] {
    // m₁ = ℓ₁ = ℓ₂ = 1.
    let [a, b, wa, wb] = *s;
    let (sd, cd) = (a - b).sin_cos();
    let den = 1.0 + m2 * sd * sd;
    let acc_a = (m2 * G * b.sin() * cd - m2 * sd * (wa * wa * cd + wb * wb) - (1.0 + m2) * G * a.sin()) / den;
    let acc_b = ((1.0 + m2) * (wa * wa * sd - G * b.sin() + G * a.sin() * cd) + m2 * wb * wb * sd * cd) / den;
    [wa, wb, acc_a, acc_b]
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (a1, a2, m2) = (p["a1"].to_radians(), p["a2"].to_radians(), p["m2"]);
    let go = |a: f64| rk4([a, a2, 0.0, 0.0], 0.001, duration, |_, s| rate(m2, s));
    Box::new(Double { m2, track: go(a1), twin: go(a1 + p["offset"].to_radians()) })
}

fn bobs(s: &[f64; 4]) -> ([f64; 2], [f64; 2]) {
    let p = [s[0].sin(), -s[0].cos()];
    (p, [p[0] + s[1].sin(), p[1] - s[1].cos()])
}

impl Double {
    fn energy(&self, s: &[f64; 4]) -> f64 {
        let [a, b, wa, wb] = *s;
        let t = 0.5 * wa * wa + 0.5 * self.m2 * (wa * wa + wb * wb + 2.0 * wa * wb * (a - b).cos());
        // Measured from the lowest configuration, so it is never negative.
        t + G * (1.0 - a.cos()) + self.m2 * G * (2.0 - a.cos() - b.cos())
    }
    fn gap(&self, i: usize) -> f64 {
        let (_, p) = bobs(&self.track.states[i]);
        let (_, q) = bobs(&self.twin.states[i]);
        (p[0] - q[0]).hypot(p[1] - q[1])
    }
}

impl Scene for Double {
    fn frame(&self, t: f64) -> Frame {
        let (s, u) = (self.track.at(t), self.twin.at(t));
        let ((p1, p2), (q1, q2)) = (bobs(&s), bobs(&u));
        let trail = self.track.until(t).iter().rev().take(3000).step_by(15).map(|s| bobs(s).1).collect();
        Frame {
            t,
            panels: vec![stage(
                "Double pendulum and its twin",
                [-2.3, -2.3, 2.3, 2.3],
                vec![
                    line(trail, Ink::Secondary, 1.5),
                    line(vec![[0.0, 0.0], q1, q2], Ink::Faint, 1.5),
                    disc(q1, 6.0, Ink::Faint),
                    disc(q2, 8.0, Ink::Muted),
                    line(vec![[0.0, 0.0], p1, p2], Ink::Text, 2.5),
                    disc(p1, 11.0, Ink::Warm),
                    disc(p2, 13.0, Ink::Primary),
                ],
            )],
            readouts: vec![
                readout("Distance between twins", (p2[0] - q2[0]).hypot(p2[1] - q2[1]), "m"),
                readout("Total energy", self.energy(&s), "J"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pts = (0..self.track.states.len())
            .step_by(70)
            .map(|i| [i as f64 * self.track.dt, self.gap(i).max(1e-9).log10()])
            .collect();
        vec![timeline("Separation of the twins", "log₁₀ distance (m)", vec![series("Separation", Ink::Primary, pts)])]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let rod =
            |f: &dyn Fn(&[f64; 4]) -> f64| self.track.states.iter().map(|s| (f(s) - 1.0).abs()).fold(0.0, f64::max);
        let scale = G * (1.0 + 2.0 * self.m2);
        let e0 = self.energy(&self.track.states[0]);
        let drift = self.track.states.iter().map(|s| (self.energy(s) - e0).abs() / scale).fold(0.0, f64::max);
        vec![
            proved(
                "Upper rod is rigid",
                &format!("{NS}.ConfigurationSpace.norm_toSpace_fst"),
                rod(&|s| {
                    let (p, _) = bobs(s);
                    p[0].hypot(p[1])
                }),
                1e-12,
            ),
            proved(
                "Lower rod is rigid",
                &format!("{NS}.ConfigurationSpace.norm_toSpace_snd_sub_fst"),
                rod(&|s| {
                    let (p, q) = bobs(s);
                    (q[0] - p[0]).hypot(q[1] - p[1])
                }),
                1e-12,
            ),
            standard("Energy is conserved", drift, 1e-5),
        ]
    }
}
