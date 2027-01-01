use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const MODES: i32 = 60;
const LEFT: f64 = -6.0;
const RIGHT: f64 = 16.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "massive-wave",
            title: "A wave with mass",
            domain: Domain::Particles,
            idea: "Give a field a mass, and its waves fall behind light. Slow ones stop running and only oscillate.",
            explore: &[
                "Set the mass to zero. The packet keeps up with the light front and keeps its shape.",
                "Add mass. The packet falls behind, spreads out, and its crests overtake it.",
                "Lower the wave number. With little motion, nearly all the energy is mass.",
            ],
            equation: r"\omega = \sqrt{k^2 + m^2}",
            duration: 12.0,
        },
        vec![
            param("mass", "m", "Mass", "", [0.0, 5.0, 0.1], 2.0),
            param("k", "k", "Wave number", "", [2.5, 6.0, 0.1], 3.0),
            param("width", "σ", "Width of the packet", "", [1.2, 2.5, 0.05], 1.2),
        ],
        vec![
            defines("KleinGordon.Spacetime.equation", "The equation of the field, in units with c = ħ = 1."),
            defines("KleinGordon.dispersion", "Frequency of a wave, √(k² + m²) with k = 2πξ."),
            checks("KleinGordon.dispersion_zero", "Without mass the frequency is the wave number."),
        ],
    )
}

/// A packet of plane waves, each with wave number, frequency and weight.
struct Wave {
    mass: f64,
    k: f64,
    modes: Vec<[f64; 3]>,
}

fn omega(k: f64, m: f64) -> f64 {
    k.hypot(m)
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let (m, k0, width) = (p["mass"], p["k"], p["width"]);
    // Gaussian weights out to 4.5 standard deviations.
    let step = 4.5 / f64::from(MODES) / width;
    let mut modes: Vec<[f64; 3]> = (-MODES..=MODES)
        .map(|i| {
            let d = f64::from(i) * step;
            [k0 + d, omega(k0 + d, m), (-0.5 * (d * width).powi(2)).exp()]
        })
        // Keep the waves that run to the right.
        .filter(|q| q[0] > 1e-9)
        .collect();
    let sum: f64 = modes.iter().map(|q| q[2]).sum();
    modes.iter_mut().for_each(|q| q[2] /= sum);
    Box::new(Wave { mass: m, k: k0, modes })
}

impl Wave {
    /// The field and its quarter-turned partner at `n + 1` even places.
    fn sample(&self, t: f64, x0: f64, x1: f64, n: usize) -> Vec<[f64; 3]> {
        let h = (x1 - x0) / n as f64;
        let mut out: Vec<[f64; 3]> = (0..=n).map(|i| [x0 + i as f64 * h, 0.0, 0.0]).collect();
        for [k, w, c] in &self.modes {
            let (ds, dc) = (k * h).sin_cos();
            let (mut s, mut co) = (k * x0 - w * t).sin_cos();
            for p in &mut out {
                p[1] += c * co;
                p[2] += c * s;
                (co, s) = (co * dc - s * ds, s * dc + co * ds);
            }
        }
        out
    }
    fn field(&self, x: f64, t: f64) -> f64 {
        self.modes.iter().map(|[k, w, c]| c * (k * x - w * t).cos()).sum()
    }
    /// Mean speed of the packet, weighted as |ψ|² is.
    fn speed(&self) -> f64 {
        let all: f64 = self.modes.iter().map(|q| q[2] * q[2]).sum();
        self.modes.iter().map(|[k, w, c]| c * c * k / w).sum::<f64>() / all
    }
}

impl Scene for Wave {
    fn frame(&self, t: f64) -> Frame {
        let wave = self.sample(t, LEFT, RIGHT, 440);
        let hull = |s: f64| wave.iter().map(|p| [p[0], s * p[1].hypot(p[2])]).collect::<Vec<_>>();
        let centre = self.speed() * t;
        let mut prims = vec![
            line(vec![[LEFT, 0.0], [RIGHT, 0.0]], Ink::Faint, 1.0),
            dashed(hull(1.0), Ink::Muted, 1.0),
            dashed(hull(-1.0), Ink::Muted, 1.0),
            line(wave.iter().map(|p| [p[0], p[1]]).collect(), Ink::Primary, 2.5),
            line(vec![[centre, -1.1], [centre, 1.1]], Ink::Secondary, 1.5),
            label([centre, -1.28], "packet", Ink::Text),
        ];
        prims.push(dashed(vec![[t, -1.1], [t, 1.1]], Ink::Warm, 1.5));
        prims.push(label([t, 1.18], "light", Ink::Text));
        let w = omega(self.k, self.mass);
        Frame {
            t,
            panels: vec![graph("The field", [LEFT, -1.4, RIGHT, 1.4], ["position", "field"], prims)],
            readouts: vec![
                readout("Speed of the packet", self.speed(), "c"),
                readout("Speed of a crest", w / self.k, "c"),
                readout("Frequency", w, ""),
                readout("Behind light", t - centre, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        vec![chart(
            "Frequency against wave number",
            "wave number",
            "frequency",
            vec![
                series("With this mass", Ink::Primary, curve(0.0, 8.0, 120, |k| omega(k, self.mass))),
                series("Light", Ink::Warm, vec![[0.0, 0.0], [8.0, 8.0]]),
                series("Now", Ink::Muted, vec![[self.k, 0.0], [self.k, omega(self.k, self.mass)]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Second differences with step 1e-3: error near ω⁴h²/12, below 1e-3 of ω² for the fastest wave here.
        let h = 1e-3;
        let bend = |f: &dyn Fn(f64) -> f64| (f(h) - 2.0 * f(0.0) + f(-h)) / (h * h);
        let scale = omega(self.k, self.mass).powi(2);
        let equation = (0..40)
            .map(|i| (0.3 * f64::from(i) - 2.0, 0.2 * f64::from(i)))
            .map(|(x, t)| {
                let space = bend(&|d| self.field(x + d, t));
                (bend(&|d| self.field(x, t + d)) - space + self.mass.powi(2) * self.field(x, t)).abs() / scale
            })
            .fold(0.0, f64::max);
        // Where the packet is, measured from the drawn field at two times.
        let centre = |t: f64| {
            let p = self.sample(t, -30.0, 40.0, 1400);
            let weight = |q: &[f64; 3]| q[1] * q[1] + q[2] * q[2];
            p.iter().map(|q| q[0] * weight(q)).sum::<f64>() / p.iter().map(weight).sum::<f64>()
        };
        let moved = (centre(6.0) - centre(0.0)) / 6.0;
        let mut laws = vec![
            standard("The field obeys the Klein–Gordon equation", equation, 1e-4),
            standard("The packet moves at k/ω, averaged over its waves", (moved - self.speed()).abs(), 1e-4),
        ];
        if self.mass == 0.0 {
            let worst = self.modes.iter().map(|[k, w, _]| (w - k.abs()).abs()).fold(0.0, f64::max);
            laws.push(proved("Without mass, frequency is wave number", "KleinGordon.dispersion_zero", worst, 1e-15));
        }
        laws
    }
}
