use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Prim, SceneSpec};
use std::f64::consts::TAU;

const NS: &str = "Electromagnetism.ElectromagneticPotential";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "light-wave",
            title: "Light wave",
            domain: Domain::Electromagnetism,
            idea: "Light is an electric and a magnetic field that keep each other going.",
            explore: &[
                "Set the phase to 90°. The electric arrow draws a circle: circular polarization.",
                "Halve the wavelength. The fields swing twice as fast, and the wave moves no faster.",
                "Set one amplitude to zero. The light is then polarized in one direction.",
            ],
            equation: r"\mathbf B = \tfrac1c\,\hat{\mathbf k}\times\mathbf E",
            duration: 12.0,
        },
        vec![
            param("ey", "E_y", "Sideways amplitude", "", [0.0, 1.0, 0.05], 0.0),
            param("ez", "E_z", "Upward amplitude", "", [0.1, 1.0, 0.05], 1.0),
            param("lambda", "λ", "Wavelength", "", [1.5, 6.0, 0.1], 3.0),
            param("phase", "φ", "Phase between them", "°", [0.0, 180.0, 5.0], 0.0),
        ],
        vec![
            defines(&format!("{NS}.harmonicWaveX"), "A harmonic wave that travels along x, in units with c = 1."),
            checks(&format!("{NS}.harmonicWaveX_isPlaneWave"), "It is a plane wave, a function of x − ct alone."),
            checks(
                &format!("{NS}.IsPlaneWave.electricField_space_deriv_eq_time_deriv"),
                "Its slope in space is its rate in time, divided by −c.",
            ),
        ],
    )
}

struct Wave {
    e: [f64; 2],
    k: f64,
    phase: f64,
}

impl Wave {
    /// `(E_y, E_z)` at position `x`.
    fn electric(&self, t: f64, x: f64) -> [f64; 2] {
        let a = self.k * (x - t);
        [self.e[0] * (a + self.phase).cos(), self.e[1] * a.cos()]
    }
    /// `B = x̂ × E` with `c = 1`.
    fn magnetic(&self, t: f64, x: f64) -> [f64; 2] {
        let [y, z] = self.electric(t, x);
        [-z, y]
    }
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Wave { e: [p["ey"], p["ez"]], k: TAU / p["lambda"], phase: p["phase"].to_radians() })
}

const LENGTH: f64 = 7.0;

impl Scene for Wave {
    fn frame(&self, t: f64) -> Frame {
        let to = |x: f64, v: [f64; 2]| project([x - LENGTH / 2.0, v[0], v[1]], -0.45, 0.42);
        let axis = vec![to(0.0, [0.0; 2]), to(LENGTH + 0.4, [0.0; 2])];
        let mut prims = vec![line(axis, Ink::Muted, 1.5)];
        for i in 0..=36 {
            let x = LENGTH * f64::from(i) / 36.0;
            prims.push(line(vec![to(x, [0.0; 2]), to(x, self.magnetic(t, x))], Ink::Secondary, 1.2));
            prims.push(line(vec![to(x, [0.0; 2]), to(x, self.electric(t, x))], Ink::Primary, 1.2));
        }
        let trace = |f: &dyn Fn(f64) -> [f64; 2]| {
            (0..=120).map(|i| LENGTH * f64::from(i) / 120.0).map(|x| to(x, f(x))).collect()
        };
        prims.push(line(trace(&|x| self.magnetic(t, x)), Ink::Secondary, 2.2));
        prims.push(line(trace(&|x| self.electric(t, x)), Ink::Primary, 2.2));
        prims.push(label(to(LENGTH + 0.6, [0.0; 2]), "x", Ink::Muted));
        let (e, b) = (self.electric(t, 0.0), self.magnetic(t, 0.0));
        let history: Vec<_> = (0..=90).map(|i| self.electric(t - TAU / self.k * f64::from(i) / 90.0, 0.0)).collect();
        let head = vec![
            Prim::Line { pts: history, ink: Ink::Faint, w: 2.0, dash: false },
            arrow([0.0; 2], b, Ink::Secondary),
            arrow([0.0; 2], e, Ink::Primary),
            label([e[0] * 1.15, e[1] * 1.15], "E", Ink::Primary),
            label([b[0] * 1.15, b[1] * 1.15], "B", Ink::Secondary),
        ];
        Frame {
            t,
            panels: vec![
                stage("The wave in space", [-4.0, -2.3, 4.0, 2.3], prims),
                stage("Facing the light", [-1.5, -1.5, 1.5, 1.5], head),
            ],
            readouts: vec![
                readout("Electric field", e[0].hypot(e[1]), ""),
                readout("Magnetic field", b[0].hypot(b[1]), ""),
                readout("Frequency", self.k / TAU, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pts = |k: usize| (0..=300).map(|i| 0.04 * f64::from(i)).map(|t| [t, self.electric(t, 0.0)[k]]).collect();
        vec![timeline(
            "Electric field at one place",
            "field",
            vec![series("Upward", Ink::Primary, pts(1)), series("Sideways", Ink::Tertiary, pts(0))],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let h = 1e-5;
        let (mut wave, mut right) = (0.0f64, 0.0f64);
        for i in 0..400 {
            let (t, x) = (0.03 * f64::from(i), 0.017 * f64::from(i));
            let (e, b) = (self.electric(t, x), self.magnetic(t, x));
            right = right.max((e[0] * b[0] + e[1] * b[1]).abs()).max((e[0].hypot(e[1]) - b[0].hypot(b[1])).abs());
            let (p, m) = (self.electric(t, x + h), self.electric(t, x - h));
            let (f, g) = (self.electric(t + h, x), self.electric(t - h, x));
            for j in 0..2 {
                wave = wave.max(((p[j] - m[j] + f[j] - g[j]) / (2.0 * h)).abs());
            }
        }
        vec![
            proved(
                "Space slope balances time slope",
                &format!("{NS}.IsPlaneWave.electricField_space_deriv_eq_time_deriv"),
                wave,
                1e-8,
            ),
            standard("E and B stay perpendicular and equally strong", right, 1e-14),
        ]
    }
}
