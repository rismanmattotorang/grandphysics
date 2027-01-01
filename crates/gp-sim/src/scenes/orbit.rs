use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::TAU;

const NS: &str = "ClassicalMechanics.VisViva";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "orbit",
            title: "Orbits and vis-viva",
            domain: Domain::Mechanics,
            idea: "How fast an orbiting body moves depends only on where it is and the size of its orbit.",
            explore: &[
                "Set the eccentricity to zero. The speed becomes constant, √(GM/r).",
                "Raise the eccentricity. The equal-time wedges keep equal areas.",
                "Quadruple the central mass. The speed doubles.",
            ],
            equation: r"v^2 = GM\left(\frac{2}{r} - \frac{1}{a}\right)",
            duration: 16.0,
        },
        vec![
            param("gm", "GM", "Gravitational parameter", "AU³/yr²", [5.0, 160.0, 1.0], 39.5),
            param("a", "a", "Semi-major axis", "AU", [0.5, 2.0, 0.05], 1.0),
            param("e", "e", "Eccentricity", "", [0.0, 0.85, 0.01], 0.5),
        ],
        vec![
            defines(&format!("{NS}.speedCircular"), "Speed on a circular orbit."),
            checks(&format!("{NS}.speedCircular_sq"), "v² = GM/r when the orbit is a circle."),
            checks(&format!("{NS}.specificOrbitalEnergy_speedCircular"), "Circular orbits have energy −GM/2r."),
        ],
    )
}

struct Orbit {
    gm: f64,
    a: f64,
    e: f64,
    period: f64,
    /// Scene seconds per orbit.
    loop_time: f64,
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (gm, a, e) = (p["gm"], p["a"], p["e"]);
    Box::new(Orbit { gm, a, e, period: TAU * (a * a * a / gm).sqrt(), loop_time: duration / 2.0 })
}

impl Orbit {
    /// Solves Kepler's equation `M = E − e sin E` by Newton iteration.
    fn state(&self, t: f64) -> ([f64; 2], [f64; 2]) {
        let m = TAU * (t / self.loop_time).rem_euclid(1.0);
        let mut ecc = if self.e > 0.7 { std::f64::consts::PI } else { m };
        for _ in 0..30 {
            ecc -= (ecc - self.e * ecc.sin() - m) / (1.0 - self.e * ecc.cos());
        }
        let b = self.a * (1.0 - self.e * self.e).sqrt();
        let (s, c) = ecc.sin_cos();
        let rate = TAU / self.period / (1.0 - self.e * c);
        ([self.a * (c - self.e), b * s], [-self.a * s * rate, b * c * rate])
    }
    fn energy(&self, (r, v): ([f64; 2], [f64; 2])) -> f64 {
        0.5 * (v[0] * v[0] + v[1] * v[1]) - self.gm / r[0].hypot(r[1])
    }
}

impl Scene for Orbit {
    fn frame(&self, t: f64) -> Frame {
        let (r, v) = self.state(t);
        let (dist, speed) = (r[0].hypot(r[1]), v[0].hypot(v[1]));
        let b = self.a * (1.0 - self.e * self.e).sqrt();
        let path = circle([0.0, 0.0], 1.0).into_iter().map(|[x, y]| [self.a * (x - self.e), b * y]).collect();
        let reach = self.a * (1.0 + self.e) * 1.15;
        let vmax = (self.gm / self.a * (1.0 + self.e) / (1.0 - self.e)).sqrt();
        let mut prims = vec![line(path, Ink::Muted, 1.5)];
        for k in 0..6 {
            let start = self.loop_time * f64::from(k) / 6.0;
            let mut wedge = vec![[0.0, 0.0]];
            wedge.extend((0..=12).map(|i| self.state(start + self.loop_time / 12.0 * f64::from(i) / 12.0).0));
            prims.push(gp_scene::Prim::Area { pts: wedge, ink: Ink::Secondary, alpha: 0.18 });
        }
        prims.extend([
            disc([0.0, 0.0], 15.0, Ink::Warm),
            arrow(r, [r[0] + v[0] / vmax * 0.5 * reach, r[1] + v[1] / vmax * 0.5 * reach], Ink::Secondary),
            disc(r, 8.0, Ink::Primary),
        ]);
        Frame {
            t,
            panels: vec![stage(
                "Orbit, with equal-time wedges",
                [-reach, -reach * 0.8, reach * 0.9, reach * 0.8],
                prims,
            )],
            readouts: vec![
                readout("Distance", dist, "AU"),
                readout("Speed", speed, "AU/yr"),
                readout("Period", self.period, "yr"),
                readout("Energy per mass", self.energy((r, v)), "AU²/yr²"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pick = |f: &dyn Fn([f64; 2], [f64; 2]) -> f64| {
            (0..=240)
                .map(|i| f64::from(i) / 240.0 * self.loop_time * 2.0)
                .map(|t| {
                    let (r, v) = self.state(t);
                    [t, f(r, v)]
                })
                .collect()
        };
        vec![timeline(
            "Speed along the orbit",
            "speed (AU/yr)",
            vec![
                series("Speed", Ink::Primary, pick(&|_, v| v[0].hypot(v[1]))),
                series(
                    "Circular speed at same distance",
                    Ink::Muted,
                    pick(&|r, _| (self.gm / r[0].hypot(r[1])).sqrt()),
                ),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let worst = |f: &dyn Fn([f64; 2], [f64; 2]) -> f64| {
            (0..200)
                .map(|i| self.state(f64::from(i) / 200.0 * self.loop_time))
                .map(|(r, v)| f(r, v).abs())
                .fold(0.0, f64::max)
        };
        let v2 = |v: [f64; 2]| v[0] * v[0] + v[1] * v[1];
        let mut out = vec![standard(
            "Vis-viva holds on the ellipse",
            worst(&|r, v| v2(v) / (self.gm * (2.0 / r[0].hypot(r[1]) - 1.0 / self.a)) - 1.0),
            1e-9,
        )];
        if self.e == 0.0 {
            out.push(proved(
                "Circular speed squared is GM/r",
                &format!("{NS}.speedCircular_sq"),
                worst(&|r, v| v2(v) * r[0].hypot(r[1]) / self.gm - 1.0),
                1e-9,
            ));
            out.push(proved(
                "Circular energy is −GM/2r",
                &format!("{NS}.specificOrbitalEnergy_speedCircular"),
                worst(&|r, v| self.energy((r, v)) / (-self.gm / (2.0 * r[0].hypot(r[1]))) - 1.0),
                1e-9,
            ));
        }
        out
    }
}
