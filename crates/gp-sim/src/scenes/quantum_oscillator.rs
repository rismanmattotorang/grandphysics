use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "QuantumMechanics.OneDimension.HarmonicOscillator";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "quantum-oscillator",
            title: "Quantum oscillator",
            domain: Domain::Quantum,
            idea: "One energy level never moves. Motion appears only when two levels are mixed.",
            explore: &[
                "Set the mix to zero. The probability stands perfectly still.",
                "Mix levels 0 and 1. The cloud swings at the classical frequency.",
                "Mix levels 0 and 2. The cloud breathes instead of swinging.",
            ],
            equation: r"i\hbar\,\partial_t\psi = -\frac{\hbar^2}{2m}\psi'' + \tfrac12 m\omega^2x^2\,\psi",
            duration: 12.0,
        },
        vec![
            param("n", "n", "First level", "", [0.0, 8.0, 1.0], 0.0),
            param("j", "j", "Second level", "", [0.0, 8.0, 1.0], 1.0),
            param("mix", "p", "Share of second level", "", [0.0, 1.0, 0.05], 0.5),
            param("omega", "ω", "Frequency", "rad/s", [0.5, 3.0, 0.1], 1.0),
        ],
        vec![
            defines(&format!("{NS}.eigenfunction"), "ψₙ, in units with ħ = m = 1."),
            defines(&format!("{NS}.eigenValue"), "Eₙ = (n + ½)ħω."),
            checks(&format!("{NS}.schrodingerOperator_eigenfunction"), "Hψₙ = Eₙψₙ."),
            checks(&format!("{NS}.eigenfunction_normalized"), "Each level has total probability 1."),
            checks(&format!("{NS}.eigenfunction_orthonormal"), "Different levels are orthogonal."),
        ],
    )
}

struct Quantum {
    n: usize,
    j: usize,
    a: f64,
    b: f64,
    omega: f64,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let (n, j) = (p["n"] as usize, p["j"] as usize);
    let mix = if n == j { 0.0 } else { p["mix"] };
    Box::new(Quantum { n, j, a: (1.0 - mix).sqrt(), b: mix.sqrt(), omega: p["omega"] })
}

impl Quantum {
    /// Normalized recurrence `φₙ₊₁ = √(2/(n+1)) y φₙ − √(n/(n+1)) φₙ₋₁`, which
    /// avoids the overflow of `2ⁿ n!` in the textbook form.
    fn psi(&self, n: usize, x: f64) -> f64 {
        let y = x * self.omega.sqrt();
        let (mut prev, mut cur) = (0.0, (self.omega / std::f64::consts::PI).powf(0.25) * (-0.5 * y * y).exp());
        for k in 0..n {
            let k = k as f64;
            (prev, cur) = (cur, (2.0 / (k + 1.0)).sqrt() * y * cur - (k / (k + 1.0)).sqrt() * prev);
        }
        cur
    }
    fn energy(&self, n: usize) -> f64 {
        (n as f64 + 0.5) * self.omega
    }
    fn wave(&self, x: f64, t: f64) -> [f64; 2] {
        let (u, w) = (self.a * self.psi(self.n, x), self.b * self.psi(self.j, x));
        let ((s1, c1), (s2, c2)) = ((self.energy(self.n) * t).sin_cos(), (self.energy(self.j) * t).sin_cos());
        [u * c1 + w * c2, -(u * s1 + w * s2)]
    }
    fn density(&self, x: f64, t: f64) -> f64 {
        let [re, im] = self.wave(x, t);
        re * re + im * im
    }
    /// Comfortably past the classical turning point of the highest level used.
    fn reach(&self) -> f64 {
        ((2 * self.n.max(self.j) + 1) as f64 / self.omega).sqrt() + 3.5 / self.omega.sqrt()
    }
    fn integrate(&self, f: impl Fn(f64) -> f64) -> f64 {
        let (r, n) = (self.reach() * 1.6, 2000);
        let h = 2.0 * r / f64::from(n);
        (0..=n).map(|i| f(-r + f64::from(i) * h)).sum::<f64>() * h
    }
}

impl Scene for Quantum {
    fn frame(&self, t: f64) -> Frame {
        let r = self.reach();
        let mean = self.integrate(|x| x * self.density(x, t));
        let top = 1.6 * self.omega.sqrt().max(0.5);
        let amp = 1.1 * self.omega.powf(0.25);
        Frame {
            t,
            panels: vec![
                graph(
                    "Where the particle may be found",
                    [-r, 0.0, r, top * 0.75],
                    ["position", "probability density"],
                    vec![
                        line(
                            curve(-r, r, 120, |x| {
                                (0.5 * (self.omega * x).powi(2) / (self.omega * (self.n.max(self.j) + 1) as f64)
                                    * 0.25
                                    * top)
                                    .min(top)
                            }),
                            Ink::Faint,
                            1.5,
                        ),
                        area(curve(-r, r, 240, |x| self.density(x, t)), 0.0, Ink::Primary, 0.3),
                        line(curve(-r, r, 240, |x| self.density(x, t)), Ink::Primary, 2.5),
                        dashed(vec![[mean, 0.0], [mean, top * 0.6]], Ink::Warm, 1.5),
                        label([mean, top * 0.65], "average", Ink::Warm),
                    ],
                ),
                graph(
                    "Wave function",
                    [-r, -amp, r, amp],
                    ["position", "amplitude"],
                    vec![
                        line(vec![[-r, 0.0], [r, 0.0]], Ink::Faint, 1.0),
                        line(curve(-r, r, 240, |x| self.wave(x, t)[0]), Ink::Secondary, 2.0),
                        line(curve(-r, r, 240, |x| self.wave(x, t)[1]), Ink::Tertiary, 2.0),
                        label([-r * 0.75, amp * 0.85], "real", Ink::Secondary),
                        label([-r * 0.75, amp * 0.68], "imaginary", Ink::Tertiary),
                    ],
                ),
            ],
            readouts: vec![
                readout("Average position", mean, ""),
                readout(
                    "Average energy",
                    self.a * self.a * self.energy(self.n) + self.b * self.b * self.energy(self.j),
                    "ħ",
                ),
                readout("Beat frequency", (self.energy(self.n) - self.energy(self.j)).abs(), "rad/s"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        vec![timeline(
            "Average position",
            "position",
            vec![series(
                "⟨x⟩",
                Ink::Warm,
                (0..=120)
                    .map(|i| f64::from(i) / 10.0)
                    .map(|t| [t, self.integrate(|x| x * self.density(x, t))])
                    .collect(),
            )],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let levels = [self.n, self.j];
        let norm = levels.iter().map(|&n| (self.integrate(|x| self.psi(n, x).powi(2)) - 1.0).abs()).fold(0.0, f64::max);
        let h = 1e-3;
        let tise = levels
            .iter()
            .flat_map(|&n| (-40..=40).map(move |i| (n, f64::from(i) / 40.0 * self.reach())))
            .map(|(n, x)| {
                let second = (self.psi(n, x + h) - 2.0 * self.psi(n, x) + self.psi(n, x - h)) / (h * h);
                (-0.5 * second + 0.5 * (self.omega * x).powi(2) * self.psi(n, x) - self.energy(n) * self.psi(n, x))
                    .abs()
                    / self.energy(n)
            })
            .fold(0.0, f64::max);
        let mut out = vec![
            proved("The Schrödinger equation holds", &format!("{NS}.schrodingerOperator_eigenfunction"), tise, 1e-4),
            proved("Total probability is 1", &format!("{NS}.eigenfunction_normalized"), norm, 1e-9),
        ];
        if self.n != self.j {
            let overlap = self.integrate(|x| self.psi(self.n, x) * self.psi(self.j, x)).abs();
            out.push(proved("Levels are orthogonal", &format!("{NS}.eigenfunction_orthonormal"), overlap, 1e-9));
        }
        out
    }
}
