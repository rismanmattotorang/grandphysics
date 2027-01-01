use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::TAU;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "plane-wave",
            title: "Travelling wave",
            domain: Domain::Waves,
            idea: "The shape travels, the medium does not: each point only moves up and down.",
            explore: &[
                "Follow the marked dot. It never drifts sideways.",
                "Halve the wavelength. The frequency doubles and the speed stays.",
                "Turn on the reflected wave. Two travelling waves make a standing one.",
            ],
            equation: r"\partial_t^2 f = c^2\,\partial_x^2 f",
            duration: 12.0,
        },
        vec![
            param("amp", "A", "Amplitude", "m", [0.1, 1.0, 0.05], 0.6),
            param("lambda", "λ", "Wavelength", "m", [1.0, 8.0, 0.1], 4.0),
            param("c", "c", "Wave speed", "m/s", [0.2, 4.0, 0.1], 1.5),
            param("back", "R", "Reflected part", "", [0.0, 1.0, 0.05], 0.0),
        ],
        vec![
            defines("ClassicalMechanics.planeWave", "f(x, t) = f₀(x − ct)."),
            checks("ClassicalMechanics.planeWave_waveEquation", "Every plane wave solves the wave equation."),
        ],
    )
}

struct Wave {
    amp: f64,
    k: f64,
    c: f64,
    back: f64,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Wave { amp: p["amp"], k: TAU / p["lambda"], c: p["c"], back: p["back"] })
}

impl Wave {
    fn at(&self, x: f64, t: f64) -> f64 {
        self.amp * ((self.k * (x - self.c * t)).sin() + self.back * (self.k * (x + self.c * t)).sin())
    }
}

const SPAN: f64 = 12.0;

impl Scene for Wave {
    fn frame(&self, t: f64) -> Frame {
        let h = self.amp * (1.0 + self.back) * 1.3;
        let crest = (TAU / 4.0 / self.k + self.c * t).rem_euclid(TAU / self.k)
            + TAU / self.k * (0.4 * SPAN * self.k / TAU).floor();
        let mark = SPAN / 2.0;
        let y = self.at(mark, t);
        let vel = (self.at(mark, t + 1e-5) - self.at(mark, t - 1e-5)) / 2e-5;
        let mut prims = vec![line(vec![[0.0, 0.0], [SPAN, 0.0]], Ink::Faint, 1.0)];
        if self.back > 0.0 {
            prims.push(dashed(
                curve(0.0, SPAN, 240, |x| self.amp * (self.k * (x - self.c * t)).sin()),
                Ink::Muted,
                1.0,
            ));
            prims.push(dashed(
                curve(0.0, SPAN, 240, |x| self.amp * self.back * (self.k * (x + self.c * t)).sin()),
                Ink::Warm,
                1.0,
            ));
        }
        prims.push(line(curve(0.0, SPAN, 300, |x| self.at(x, t)), Ink::Primary, 2.5));
        prims.push(gp_scene::Prim::Dots { pts: curve(0.0, SPAN, 40, |x| self.at(x, t)), r: 2.5, ink: Ink::Secondary });
        prims.push(dashed(vec![[mark, -h], [mark, h]], Ink::Faint, 1.0));
        prims.push(arrow([mark, y], [mark, y + 0.5 * vel / (self.k * self.c * (1.0 + self.back))], Ink::Warm));
        prims.push(disc([mark, y], 7.0, Ink::Warm));
        if self.back == 0.0 && crest < SPAN {
            prims.push(label([crest, self.amp * 1.15], "crest", Ink::Text));
        }
        Frame {
            t,
            panels: vec![graph(
                "Displacement along the medium",
                [0.0, -h, SPAN, h],
                ["position (m)", "displacement (m)"],
                prims,
            )],
            readouts: vec![
                readout("Frequency", self.c * self.k / TAU, "Hz"),
                readout("Marked point", y, "m"),
                readout("Marked point velocity", vel, "m/s"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        vec![timeline(
            "Marked point",
            "displacement (m)",
            vec![series("f(6 m, t)", Ink::Warm, curve(0.0, 12.0, 240, |t| self.at(SPAN / 2.0, t)))],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let h = 1e-3;
        let curvature = |f: &dyn Fn(f64) -> f64| (f(h) - 2.0 * f(0.0) + f(-h)) / (h * h);
        let scale = self.amp * (1.0 + self.back) * (self.k * self.c).powi(2);
        let worst = (0..200)
            .map(|i| (f64::from(i) * 0.06, f64::from(i * 7 % 200) * 0.05))
            .map(|(x, t)| curvature(&|d| self.at(x, t + d)) - self.c * self.c * curvature(&|d| self.at(x + d, t)))
            .fold(0.0, |m: f64, r| m.max(r.abs() / scale));
        vec![proved("The wave equation holds", "ClassicalMechanics.planeWave_waveEquation", worst, 1e-4)]
    }
}
