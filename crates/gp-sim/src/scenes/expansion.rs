use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "Cosmology.FLRW.FriedmannEquation";
/// Cosmic time at the start of the scene, in billions of years.
const START: f64 = 0.5;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "expanding-universe",
            title: "Expanding universe",
            domain: Domain::Relativity,
            idea: "Galaxies do not fly through space. The space between them grows, and what fills it sets the pace.",
            explore: &[
                "Fill the universe with matter. The expansion slows down and never stops.",
                "Change to dark energy. The expansion speeds up, and the Hubble rate stays the same.",
                "Look at the arrows. A galaxy twice as far away leaves twice as fast.",
            ],
            equation: r"\left(\frac{\dot a}{a}\right)^2 = \frac{8\pi G}{3}\rho",
            duration: 12.0,
        },
        vec![
            choice("content", "Filled with", &["Matter", "Radiation", "Dark energy"]),
            param("t0", "t₀", "Time at which a = 1", "Gyr", [4.0, 12.0, 0.5], 8.0),
        ],
        vec![
            defines(&format!("{NS}.einsteinDeSitterScaleFactor"), "Matter only: a grows like t^(2/3)."),
            defines(&format!("{NS}.radiationScaleFactor"), "Radiation only: a grows like t^(1/2)."),
            defines(&format!("{NS}.deSitterScaleFactor"), "Dark energy only: a grows exponentially."),
            checks(&format!("{NS}.hubbleConstant_powerLaw"), "If a = (t/t₀)ⁿ, the Hubble rate is n/t."),
            checks(&format!("{NS}.decelerationParameter_powerLaw"), "q = (1 − n)/n. Positive means slowing down."),
            checks(&format!("{NS}.hubbleConstant_deSitterScaleFactor"), "With dark energy the rate is constant."),
            checks(&format!("{NS}.decelerationParameter_deSitterScaleFactor"), "With dark energy q = −1."),
        ],
    )
}

struct Expansion {
    /// Exponent of the power law, or `None` for exponential growth.
    power: Option<f64>,
    t0: f64,
    /// Places that do not change while space grows.
    places: Vec<[f64; 2]>,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let power = [Some(2.0 / 3.0), Some(0.5), None][p["content"] as usize];
    let mut rng = Rng(5);
    let places = (0..220).map(|_| [8.0 * rng.unit() - 4.0, 8.0 * rng.unit() - 4.0]).collect();
    Box::new(Expansion { power, t0: p["t0"], places })
}

impl Expansion {
    fn a(&self, t: f64) -> f64 {
        match self.power {
            Some(n) => (t / self.t0).powf(n),
            None => ((t - self.t0) / self.t0).exp(),
        }
    }
    fn hubble(&self, t: f64) -> f64 {
        self.power.map_or(1.0 / self.t0, |n| n / t)
    }
    fn deceleration(&self) -> f64 {
        self.power.map_or(-1.0, |n| (1.0 - n) / n)
    }
    /// How the density falls with the scale factor: 3(1 + w).
    fn dilution(&self) -> f64 {
        self.power.map_or(0.0, |n| 2.0 / n)
    }
}

impl Scene for Expansion {
    fn frame(&self, t: f64) -> Frame {
        let now = START + t;
        let (a, h) = (self.a(now), self.hubble(now));
        let inside = |p: &[f64; 2]| p[0].abs() < 2.0 && p[1].abs() < 2.0;
        let at: Vec<[f64; 2]> = self.places.iter().map(|p| [a * p[0], a * p[1]]).filter(inside).collect();
        let mut prims = vec![];
        for i in -4..=4 {
            let x = a * f64::from(i);
            if x.abs() < 2.0 {
                prims.push(line(vec![[x, -2.0], [x, 2.0]], Ink::Faint, 1.0));
                prims.push(line(vec![[-2.0, x], [2.0, x]], Ink::Faint, 1.0));
            }
        }
        for p in at.iter().step_by(6) {
            prims.push(arrow(*p, [p[0] * (1.0 + 2.0 * h), p[1] * (1.0 + 2.0 * h)], Ink::Warm));
        }
        prims.push(gp_scene::Prim::Dots { pts: at, r: 3.0, ink: Ink::Primary });
        prims.push(disc([0.0, 0.0], 6.0, Ink::Secondary));
        prims.push(label([0.0, -0.2], "here", Ink::Text));
        Frame {
            t,
            panels: vec![stage("Galaxies as seen from one of them, with their speeds", [-2.0, -2.0, 2.0, 2.0], prims)],
            readouts: vec![
                readout("Cosmic time", now, "Gyr"),
                readout("Scale factor", a, ""),
                readout("Hubble rate", h, "1/Gyr"),
                readout("Deceleration", self.deceleration(), ""),
                readout("Density, 1 at t₀", a.powf(-self.dilution()), ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn(f64) -> f64| curve(0.0, 12.0, 160, |t| f(START + t));
        vec![
            timeline("Size of space", "scale factor", vec![series("a", Ink::Primary, over(&|t| self.a(t)))]),
            timeline("Hubble rate", "1/Gyr", vec![series("H", Ink::Secondary, over(&|t| self.hubble(t)))]),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Derivatives of a alone, by central differences with relative step 1e-4, so errors are near 1e-8.
        let worst = |f: &dyn Fn(f64, f64, f64, f64) -> f64| {
            (0..=24)
                .map(|i| {
                    let t = START + 0.5 * f64::from(i);
                    let h = 1e-4 * t;
                    let (l, m, r) = (self.a(t - h), self.a(t), self.a(t + h));
                    f(t, m, (r - l) / (2.0 * h), (r - 2.0 * m + l) / (h * h)).abs()
                })
                .fold(0.0, f64::max)
        };
        let rate = worst(&|t, a, v, _| v / a / self.hubble(t) - 1.0);
        let slowing = worst(&|_, a, v, acc| -acc * a / (v * v) - self.deceleration());
        let h0 = self.hubble(self.t0);
        let friedmann = worst(&|_, a, v, _| (v / a / h0).powi(2) / a.powf(-self.dilution()) - 1.0);
        let name = |k: &str| match self.power {
            Some(_) => format!("{NS}.{k}_powerLaw"),
            None => format!("{NS}.{k}_deSitterScaleFactor"),
        };
        vec![
            proved("Measured expansion rate equals the formula", &name("hubbleConstant"), rate, 1e-6),
            proved("Measured slowing down equals q", &name("decelerationParameter"), slowing, 1e-5),
            standard("The square of the rate follows the density", friedmann, 1e-6),
        ]
    }
}
