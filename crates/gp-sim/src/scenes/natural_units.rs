use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Panel, Params, SceneSpec};

const LAST: f64 = 10.0;
/// Speed of light, gravitational constant, Boltzmann constant as PhysLib has them, and ħ, in SI.
const C: f64 = 299_792_458.0;
const G: f64 = 6.674_30e-11;
const K: f64 = 1.380_649e-23;
const HBAR: f64 = 1.054_571_817e-34;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "natural-units",
            title: "One unit is enough",
            domain: Domain::Relativity,
            idea: "Ask that light, gravity and heat all have the strength 1. Then a length also fixes a time, a mass and a temperature.",
            explore: &[
                "Set the length to 10³ m. The unit of mass comes out near that of the Sun, which has 1.5 km in these units.",
                "Move the length. Time, mass and temperature move with it, and light still covers one length in one time.",
                "Go down to 10⁻³⁵ m. Only there ħ becomes 1 as well. These are the Planck units.",
            ],
            equation: r"\begin{gathered} c = G = k_B = 1 \\ T = \frac{L}{c},\quad M = \frac{c^2 L}{G},\quad \Theta = \frac{M c^2}{k_B} \end{gathered}",
            duration: LAST,
        },
        vec![param("length", "L", "Unit of length, power of ten", "log₁₀ m", [-35.0, 12.0, 0.1], 3.0)],
        vec![
            defines("speedOfLight", "299,792,458 m/s in SI."),
            defines("gravitationalConstant", "6.67430 × 10⁻¹¹ m³/(kg s²) in SI."),
            defines("boltzmannConstant", "1.380649 × 10⁻²³ J/K in SI."),
            checks("exists_units_constants_eq_one", "There are units in which all three are 1."),
            checks("LTMCTUnitChoices.dimScale_mul_symm", "There and back again gives the old number."),
        ],
    )
}

/// Units of length, time, mass and temperature, each in SI.
type Units = [f64; 4];

/// The units that a length fixes.
fn units(length: f64) -> Units {
    let mass = C * C * length / G;
    [length, length / C, mass, mass * C * C / K]
}

/// The number for 1 SI unit of the dimension L^a·T^b·M^c·Θ^d in the units `u`. Logarithms keep the powers in range.
fn scale(u: Units, d: [i32; 4]) -> f64 {
    (0..4).map(|i| -f64::from(d[i]) * u[i].ln()).sum::<f64>().exp()
}

const CONSTANTS: [(f64, [i32; 4]); 4] =
    [(C, [1, -1, 0, 0]), (G, [3, -2, -1, 0]), (K, [2, -2, 1, -1]), (HBAR, [2, -1, 1, 0])];

struct Natural {
    power: f64,
    units: Units,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Natural { power: p["length"], units: units(10f64.powf(p["length"])) })
}

/// Name, lowest and highest power of ten, and landmarks.
type Row = (&'static str, [f64; 2], &'static [(f64, &'static str)]);

const ROWS: [Row; 4] = [
    ("length (log₁₀ m)", [-36.0, 13.0], &[(-10.0, "atom"), (0.2, "person"), (11.2, "to the Sun")]),
    ("time (log₁₀ s)", [-44.5, 4.5], &[(-24.0, "light past a proton"), (0.0, "heartbeat")]),
    ("mass (log₁₀ kg)", [-9.0, 40.0], &[(-7.7, "Planck mass"), (1.8, "person"), (30.3, "Sun")]),
    ("temperature (log₁₀ K)", [31.0, 80.0], &[(32.2, "Planck temperature")]),
];

impl Scene for Natural {
    fn frame(&self, t: f64) -> Frame {
        // A light pulse runs over five rods of one unit, one rod for each unit of time.
        let (rods, beat) = (5.0, 0.5 * t.max(0.0));
        let x = beat % rods;
        let mut race = vec![line(vec![[0.0, 0.0], [rods, 0.0]], Ink::Muted, 2.0)];
        for i in 0..=5 {
            let at = f64::from(i);
            race.push(line(vec![[at, -0.12], [at, 0.12]], Ink::Muted, 1.5));
            race.push(label([at, -0.38], format!("{i} L"), Ink::Text));
        }
        race.push(line(vec![[0.0, 0.0], [x, 0.0]], Ink::Warm, 4.0));
        race.push(disc([x, 0.0], 8.0, Ink::Warm));
        race.push(label([x.clamp(0.4, 4.6), 0.34], format!("{:.1} T", x), Ink::Text));
        // Four rows on a logarithmic scale. A power of ten is equally wide in all of them.
        let mut ladder = vec![];
        for (k, (name, [lo, hi], marks)) in ROWS.iter().enumerate() {
            let y = 3.0 - k as f64;
            let along = |p: f64| (p - lo) / (hi - lo);
            ladder.push(line(vec![[0.0, y], [1.0, y]], Ink::Muted, 1.5));
            ladder.push(label([0.22, y + 0.42], *name, Ink::Text));
            for (p, what) in *marks {
                ladder.push(line(vec![[along(*p), y - 0.07], [along(*p), y + 0.07]], Ink::Muted, 1.5));
                // Half the width of the text, so that it stays inside the picture.
                let half = 0.013 * what.chars().count() as f64;
                ladder.push(label([along(*p).clamp(half, 1.0 - half), y - 0.22], *what, Ink::Muted));
            }
            let p = self.units[k].log10();
            ladder.push(disc([along(p), y], 7.0, Ink::Primary));
            ladder.push(label([along(p), y + 0.24], format!("{p:.1}"), Ink::Primary));
        }
        let number = |k: usize| CONSTANTS[k].0 * scale(self.units, CONSTANTS[k].1);
        Frame {
            t,
            panels: vec![
                stage("Light covers one length in one time", [-0.4, -1.5, 5.4, 1.5], race),
                Panel {
                    title: "The units that belong together".into(),
                    view: [-0.03, -0.45, 1.03, 3.6],
                    equal: false,
                    axes: None,
                    prims: ladder,
                },
            ],
            readouts: vec![
                readout("Unit of time", self.units[1].log10(), "log₁₀ s"),
                readout("Unit of mass", self.units[2].log10(), "log₁₀ kg"),
                readout("Unit of temperature", self.units[3].log10(), "log₁₀ K"),
                readout("c, in these units", number(0), ""),
                readout("G, in these units", number(1), ""),
                readout("ħ, in these units", number(3).log10(), "log₁₀"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let hbar = |p: f64| (CONSTANTS[3].0 * scale(units(10f64.powf(p)), CONSTANTS[3].1)).log10();
        vec![chart(
            "Only one length makes ħ equal to 1",
            "unit of length (log₁₀ m)",
            "ħ (log₁₀)",
            vec![
                series("ħ", Ink::Primary, curve(-36.0, 12.0, 96, hbar)),
                series("ħ = 1", Ink::Muted, vec![[-36.0, 0.0], [12.0, 0.0]]),
                series("Your choice", Ink::Secondary, vec![[self.power, hbar(self.power)], [self.power, 0.0]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let one = CONSTANTS[..3].iter().map(|(v, d)| (v * scale(self.units, *d) - 1.0).abs()).fold(0.0, f64::max);
        let back = CONSTANTS
            .iter()
            .map(|(_, d)| {
                let inverse = self.units.map(|u| 1.0 / u);
                (scale(self.units, *d) * scale(inverse, *d) - 1.0).abs()
            })
            .fold(0.0, f64::max);
        // CODATA 2022 gives 1.616255(18) × 10⁻³⁵ m.
        let planck = (HBAR * G / C.powi(3)).sqrt();
        let (v, d) = CONSTANTS[3];
        vec![
            // Logarithms up to 200 carry a rounding of 200 · 2⁻⁵³ each.
            proved("c, G and k are 1 in these units", "exists_units_constants_eq_one", one, 1e-12),
            proved("There and back again gives the old number", "LTMCTUnitChoices.dimScale_mul_symm", back, 1e-12),
            standard("ħ is 1 as well at the Planck length", (v * scale(units(planck), d) - 1.0).abs(), 1e-12),
            standard("The Planck length agrees with CODATA", (planck / 1.616_255e-35 - 1.0).abs(), 1.1e-5),
        ]
    }
}
