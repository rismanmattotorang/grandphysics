use crate::{Scene, integrate::leapfrog, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::{PI, TAU};

const NS: &str = "PlasmaSpecies";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "plasma",
            title: "Ringing plasma",
            domain: Domain::Electromagnetism,
            idea: "Push the electrons of a plasma aside and they swing back together, at a rate that only the density sets.",
            explore: &[
                "Push harder. The swing gets wider, and its period stays the same.",
                "Make the plasma four times as dense. It rings twice as fast.",
                "Cool it down. The cloud around a charge shrinks, and the charge is hidden at a shorter distance.",
            ],
            equation: r"\omega_p = \sqrt{\frac{n q^2}{\varepsilon_0 m}}",
            duration: 12.0,
        },
        vec![
            param("n", "n", "Density", "", [0.5, 8.0, 0.1], 2.0),
            param("push", "ξ₀", "First push", "", [0.05, 0.4, 0.01], 0.25),
            param("temp", "T", "Temperature", "", [0.1, 2.0, 0.05], 0.5),
        ],
        vec![
            defines(&format!("{NS}.plasmaFrequency"), "Here q = m = ε₀ = k_B = 1, so it is √n."),
            checks(&format!("{NS}.plasmaOscillator_ω"), "A pushed slab is an oscillator with this frequency."),
            checks(
                &format!("{NS}.debyeLength_mul_plasmaFrequency"),
                "Shielding length times frequency is a thermal speed.",
            ),
            defines("Electromagnetism.screenedPotential", "The potential of a charge inside the cloud it attracts."),
            checks("Electromagnetism.screenedPotential_radial_equation", "It solves the shielded field equation."),
        ],
    )
}

struct Plasma {
    w: f64,
    push: f64,
    temp: f64,
    debye: f64,
    dots: Vec<[f64; 2]>,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let (n, temp) = (p["n"], p["temp"]);
    let mut rng = Rng(17);
    let dots =
        (0..(60.0 * n.sqrt() * 2.0) as usize).map(|_| [4.0 * rng.unit() - 2.0, 1.8 * rng.unit() - 0.9]).collect();
    Box::new(Plasma { w: n.sqrt(), push: p["push"], temp, debye: (temp / n).sqrt(), dots })
}

fn screened(k: f64, r: f64) -> f64 {
    (-k * r).exp() / (4.0 * PI * r)
}

impl Scene for Plasma {
    fn frame(&self, t: f64) -> Frame {
        let xi = self.push * (self.w * t).cos();
        let field = self.w * self.w * xi;
        let bar = |x0: f64, x1: f64, ink| gp_scene::Prim::Area {
            pts: vec![[x0, -1.0], [x1, -1.0], [x1, 1.0], [x0, 1.0]],
            ink,
            alpha: 0.3,
        };
        let mut prims = vec![
            line(vec![[-2.0, -1.0], [2.0, -1.0], [2.0, 1.0], [-2.0, 1.0], [-2.0, -1.0]], Ink::Faint, 1.0),
            // Where the electrons left, and where they pile up.
            bar(-2.0, -2.0 + xi, if xi > 0.0 { Ink::Warm } else { Ink::Primary }),
            bar(2.0, 2.0 + xi, if xi > 0.0 { Ink::Primary } else { Ink::Warm }),
            gp_scene::Prim::Dots { pts: self.dots.clone(), r: 4.0, ink: Ink::Warm },
            gp_scene::Prim::Dots {
                pts: self.dots.iter().map(|p| [p[0] + xi, p[1]]).collect(),
                r: 2.5,
                ink: Ink::Primary,
            },
        ];
        let reach = 1.2 * field / (self.w * self.w * 0.4);
        prims.push(arrow([-0.5 * reach, 1.2], [0.5 * reach, 1.2], Ink::Secondary));
        prims.push(label([0.0, 1.42], "electric field", Ink::Muted));
        let k = 1.0 / self.debye;
        let shield = vec![
            dashed(curve(0.08, 3.0, 160, |r| screened(0.0, r)), Ink::Muted, 1.5),
            line(curve(0.08, 3.0, 160, |r| screened(k, r)), Ink::Primary, 2.5),
            dashed(vec![[self.debye, 0.0], [self.debye, 0.6]], Ink::Secondary, 1.0),
            label([self.debye.clamp(0.5, 2.4), 0.64], "Debye length", Ink::Text),
            label([2.2, screened(0.0, 2.2) + 0.05], "bare charge", Ink::Muted),
        ];
        Frame {
            t,
            panels: vec![
                stage("The electrons swing, the heavy ions stay", [-2.5, -1.2, 2.5, 1.6], prims),
                graph("Potential of one charge", [0.0, 0.0, 3.0, 0.7], ["distance", "potential"], shield),
            ],
            readouts: vec![
                readout("Plasma frequency", self.w, "rad/s"),
                readout("Period", TAU / self.w, "s"),
                readout("Debye length", self.debye, ""),
                readout("Electric field", field, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let swing = curve(0.0, 12.0, 360, |t| self.push * (self.w * t).cos());
        vec![timeline("Shift of the electrons", "shift", vec![series("Electrons", Ink::Primary, swing)])]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // The field of two charged sheets pulls with n·ξ. Count zero crossings of that motion, without its formula.
        let n = self.w * self.w;
        let dt = 1e-3;
        let run = leapfrog(self.push, 0.0, dt, 30.0, |x| -n * x);
        let zeros: Vec<f64> = run
            .states
            .windows(2)
            .enumerate()
            .filter(|(_, s)| s[0][0] * s[1][0] < 0.0)
            .map(|(i, s)| dt * (i as f64 + s[0][0] / (s[0][0] - s[1][0])))
            .collect();
        let half = (zeros[zeros.len() - 1] - zeros[0]) / (zeros.len() - 1) as f64;
        // Leapfrog shifts the frequency by (ω·dt)²/24, at most 4e-7 here.
        let ring = (PI / half / self.w - 1.0).abs();
        let k = 1.0 / self.debye;
        let (r, h) = (2.0 * self.debye, 1e-3 * self.debye);
        let (a, b, c) = (screened(k, r - h), screened(k, r), screened(k, r + h));
        let shield = ((a - 2.0 * b + c) / (h * h) + (c - a) / (h * r)) / (k * k * b) - 1.0;
        vec![
            proved("The measured swing has the plasma frequency", &format!("{NS}.plasmaOscillator_ω"), ring, 2e-6),
            proved(
                "Debye length times frequency is the thermal speed",
                &format!("{NS}.debyeLength_mul_plasmaFrequency"),
                (self.debye * self.w - self.temp.sqrt()).abs(),
                1e-14,
            ),
            proved(
                "The shielded potential solves its equation",
                "Electromagnetism.screenedPotential_radial_equation",
                shield.abs(),
                1e-5,
            ),
        ]
    }
}
