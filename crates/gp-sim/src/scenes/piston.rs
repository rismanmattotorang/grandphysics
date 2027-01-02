use crate::{Scene, integrate::rk4, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::TAU;

const LAW: &str = "adiabatic_relation_Ua_mul_Va_eq_Ub_mul_Vb";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "piston",
            title: "Squeezing a gas",
            domain: Domain::Thermal,
            idea: "Squeeze a gas that cannot lose heat, and it gets hot. The work you do stays inside.",
            explore: &[
                "Squeeze twenty times, as a diesel engine does. The gas gets hot enough to light the fuel.",
                "Change the gas. Molecules that can also spin take part of the energy and heat up less.",
                "Compare the two curves. Without heat loss the pressure rises faster.",
            ],
            equation: r"U^{c}\,V = \text{constant}",
            duration: 12.0,
        },
        vec![
            param("squeeze", "r", "Squeeze factor", "", [1.5, 20.0, 0.5], 8.0),
            param("temp", "T₀", "Temperature at the start", "K", [250.0, 400.0, 10.0], 300.0),
            choice("gas", "Gas", &["Single atoms (helium)", "Pairs of atoms (air)"]),
        ],
        vec![
            defines("entropy", "Entropy of an ideal gas with energy U, volume V and N moles."),
            checks(LAW, "If the entropy stays, U^c · V stays too."),
            checks("adiabatic_relation_log", "The same law with logarithms."),
        ],
    )
}

struct Piston {
    squeeze: f64,
    temp: f64,
    /// Heat capacity in units of R: the energy is c·R·T for each mole.
    c: f64,
    atoms: Vec<[f64; 4]>,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let mut rng = Rng(3);
    let atoms = (0..140).map(|_| [rng.unit(), rng.unit(), rng.normal(), rng.normal()]).collect();
    Box::new(Piston { squeeze: p["squeeze"], temp: p["temp"], c: [1.5, 2.5][p["gas"] as usize], atoms })
}

/// A triangle wave: where a ball is after travelling `x` between walls at 0 and 1.
fn bounce(x: f64) -> f64 {
    1.0 - (x.rem_euclid(2.0) - 1.0).abs()
}

impl Piston {
    /// Volume as a share of the start.
    fn volume(&self, t: f64) -> f64 {
        let low = 1.0 / self.squeeze;
        low + (1.0 - low) * 0.5 * (1.0 + (TAU * t / 6.0).cos())
    }
    fn heat(&self, v: f64) -> f64 {
        self.temp * v.powf(-1.0 / self.c)
    }
    /// Entropy for each mole in units of R, 0 at the start.
    fn entropy(&self, v: f64, temp: f64) -> f64 {
        self.c * (temp / self.temp).ln() + v.ln()
    }
}

impl Scene for Piston {
    fn frame(&self, t: f64) -> Frame {
        let v = self.volume(t);
        let temp = self.heat(v);
        let pressure = temp / self.temp / v;
        let top = 3.0 * v;
        let mut prims = vec![
            gp_scene::Prim::Area {
                pts: vec![[-1.0, 0.0], [1.0, 0.0], [1.0, top], [-1.0, top]],
                ink: Ink::Warm,
                alpha: (0.05 + 0.1 * (temp / self.temp - 1.0)).min(0.6),
            },
            line(vec![[-1.0, 3.3], [-1.0, 0.0], [1.0, 0.0], [1.0, 3.3]], Ink::Muted, 3.0),
            line(vec![[-1.0, top], [1.0, top]], Ink::Text, 6.0),
            line(vec![[0.0, top], [0.0, 3.6]], Ink::Text, 3.0),
        ];
        let at = |a: &[f64; 4]| {
            [1.9 * bounce(a[0] + 0.25 * a[2] * t) - 0.95, top * (0.03 + 0.94 * bounce(a[1] + 0.25 * a[3] * t))]
        };
        prims.push(gp_scene::Prim::Dots { pts: self.atoms.iter().map(at).collect(), r: 2.5, ink: Ink::Primary });
        // Pressure against volume on logarithmic axes, where both laws are straight lines.
        let ln = |v: f64, p: f64| [v.log10(), p.log10()];
        let (low, most) = (1.0 / self.squeeze, self.heat(1.0 / self.squeeze) / self.temp * self.squeeze);
        let path = vec![
            line(vec![ln(1.0, 1.0), ln(low, most)], Ink::Primary, 2.5),
            dashed(vec![ln(1.0, 1.0), ln(low, self.squeeze)], Ink::Muted, 1.5),
            label(
                ln(low.powf(0.45), self.squeeze.powf(0.45) * 0.62 * most.powf(-0.05)),
                "if heat could leave",
                Ink::Muted,
            ),
            disc(ln(v, pressure), 7.0, Ink::Secondary),
        ];
        let (x, y) = (low.log10(), most.log10());
        Frame {
            t,
            panels: vec![
                stage("No heat passes the walls", [-1.6, -0.2, 1.6, 3.6], prims),
                graph(
                    "Pressure against volume, start at 0, 0",
                    [1.12 * x, -0.12 * y, -0.12 * x, 1.12 * y],
                    ["log₁₀ of the volume", "log₁₀ of the pressure"],
                    path,
                ),
            ],
            readouts: vec![
                readout("Temperature", temp, "K"),
                readout("Pressure, 1 at the start", pressure, ""),
                readout("Volume left", 100.0 * v, "%"),
                readout("Entropy gained", self.entropy(v, temp), "R"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = curve(0.0, 12.0, 240, |t| self.heat(self.volume(t)));
        vec![timeline("Temperature", "temperature (K)", vec![series("Gas", Ink::Warm, over)])]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Only the first law: the energy c·T changes by the work −(T/V)·dV. Halfway through, the gas is smallest.
        let speed = |t: f64| -(1.0 - 1.0 / self.squeeze) * 0.5 * TAU / 6.0 * (TAU * t / 6.0).sin();
        let run = rk4([self.temp], 3.0 / 3000.0, 3.0, |t, s| [-s[0] * speed(t) / (self.volume(t) * self.c)]);
        let end = run.at(3.0)[0];
        let v = 1.0 / self.squeeze;
        let product = ((end / self.temp).powf(self.c) * v - 1.0).abs();
        vec![
            proved("Work alone keeps U^c · V constant", LAW, product, 1e-8),
            proved(
                "No heat in or out, no change of entropy",
                "adiabatic_relation_log",
                self.entropy(v, end).abs(),
                1e-8,
            ),
        ]
    }
}
