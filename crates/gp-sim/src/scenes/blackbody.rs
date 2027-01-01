use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const H: f64 = 6.626_070_15e-34;
const C: f64 = 299_792_458.0;
const KB: f64 = 1.380_649e-23;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "blackbody",
            title: "Blackbody radiation",
            domain: Domain::Thermal,
            idea: "Hotter things glow brighter at every colour, and their peak slides toward blue.",
            explore: &[
                "Set the temperature to 5800 K. The peak sits inside visible light.",
                "Drop to 3000 K. Most of a light bulb's output is heat you cannot see.",
                "Compare with the classical curve, which runs off to infinity.",
            ],
            equation: r"B_\lambda = \frac{2hc^2}{\lambda^5}\,\frac{1}{e^{hc/\lambda k_BT}-1}",
            duration: 10.0,
        },
        vec![
            param("t1", "T", "Final temperature", "K", [1500.0, 10000.0, 100.0], 5800.0),
            param("lmax", "λ", "Longest wavelength shown", "nm", [1000.0, 4000.0, 100.0], 2500.0),
        ],
        vec![
            defines("BlackBody.spectralRadianceWave", "Planck's law per wavelength."),
            defines("BlackBody.spectralRadiance", "Planck's law per frequency."),
            checks("BlackBody.spectralRadianceWave_pos", "A warm body radiates at every wavelength."),
            checks("BlackBody.spectralRadianceWave_eq_spectralRadiance", "The two forms agree: B_λ = (c/λ²)·B_ν."),
        ],
    )
}

struct Body {
    t1: f64,
    lmax: f64,
    duration: f64,
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    Box::new(Body { t1: p["t1"], lmax: p["lmax"], duration })
}

/// W·sr⁻¹·m⁻³, with the wavelength in metres.
fn per_wavelength(lam: f64, temp: f64) -> f64 {
    2.0 * H * C * C / lam.powi(5) / (H * C / (lam * KB * temp)).exp_m1()
}

fn per_frequency(nu: f64, temp: f64) -> f64 {
    2.0 * H * nu.powi(3) / (C * C * (H * nu / (KB * temp)).exp_m1())
}

/// Wien's displacement constant over temperature, in nanometres.
fn peak_nm(temp: f64) -> f64 {
    2.897_771_955e6 / temp
}

impl Body {
    /// Heats from 1000 K, then holds for the last fifth of the loop.
    fn temp(&self, t: f64) -> f64 {
        let u = (t / (0.8 * self.duration)).clamp(0.0, 1.0);
        1000.0 + (self.t1 - 1000.0) * u * u * (3.0 - 2.0 * u)
    }
    fn kw(&self, nm: f64, temp: f64) -> f64 {
        per_wavelength(nm * 1e-9, temp) * 1e-12
    }
}

impl Scene for Body {
    fn frame(&self, t: f64) -> Frame {
        let temp = self.temp(t);
        let top = self.kw(peak_nm(self.t1), self.t1) * 1.15;
        let pts = curve(50.0, self.lmax, 300, |l| self.kw(l, temp));
        let classical = |l: f64| (2.0 * C * KB * temp / (l * 1e-9).powi(4) * 1e-12).min(top);
        let peak = peak_nm(temp);
        let sigma = 5.670_374_419e-8;
        let mut prims = vec![
            gp_scene::Prim::Area {
                pts: vec![[380.0, 0.0], [380.0, top], [750.0, top], [750.0, 0.0]],
                ink: Ink::Tertiary,
                alpha: 0.12,
            },
            label([565.0, top * 0.94], "visible", Ink::Muted),
            dashed(curve(200.0, self.lmax, 200, classical), Ink::Muted, 1.5),
            area(pts.clone(), 0.0, Ink::Warm, 0.3),
            line(pts, Ink::Warm, 2.5),
        ];
        if peak < self.lmax {
            prims.push(dashed(vec![[peak, 0.0], [peak, self.kw(peak, temp)]], Ink::Primary, 1.5));
            prims.push(disc([peak, self.kw(peak, temp)], 5.0, Ink::Primary));
        }
        Frame {
            t,
            panels: vec![graph(
                "Spectrum",
                [50.0, 0.0, self.lmax, top],
                ["wavelength (nm)", "radiance (kW/sr/m²/nm)"],
                prims,
            )],
            readouts: vec![
                readout("Temperature", temp, "K"),
                readout("Peak wavelength", peak, "nm"),
                readout("Power per area", sigma * temp.powi(4) / 1e6, "MW/m²"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let inks = [Ink::Muted, Ink::Secondary, Ink::Warm, Ink::Primary];
        let at = |f: f64| (self.t1 * f / 100.0).round() * 100.0;
        vec![chart(
            "Same body, four temperatures",
            "wavelength (nm)",
            "radiance (kW/sr/m²/nm)",
            [0.55, 0.7, 0.85, 1.0]
                .into_iter()
                .zip(inks)
                .map(|(f, ink)| {
                    series(&format!("{} K", at(f)), ink, curve(50.0, self.lmax, 160, |l| self.kw(l, at(f))))
                })
                .collect(),
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let grid = || (1..200).map(|i| 100e-9 + f64::from(i) * 20e-9);
        let lowest = grid().map(|l| per_wavelength(l, self.t1)).fold(f64::INFINITY, f64::min);
        let gap = grid()
            .map(|l| (per_wavelength(l, self.t1) / (C / (l * l) * per_frequency(C / l, self.t1)) - 1.0).abs())
            .fold(0.0, f64::max);
        vec![
            proved("Radiance is positive", "BlackBody.spectralRadianceWave_pos", (-lowest).max(0.0), 0.0),
            proved(
                "Wavelength and frequency forms agree",
                "BlackBody.spectralRadianceWave_eq_spectralRadiance",
                gap,
                1e-12,
            ),
        ]
    }
}
