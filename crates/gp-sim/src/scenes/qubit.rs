use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "fading-qubit",
            title: "A qubit loses its memory",
            domain: Domain::Quantum,
            idea: "A qubit is an arrow in a ball. Noise pulls the arrow inwards, and what it knew is gone.",
            explore: &[
                "Point the arrow straight up. This noise cannot hurt it.",
                "Lay the arrow flat. It spirals to the centre and becomes a coin toss.",
                "Switch the noise off. The arrow turns forever and stays on the surface.",
            ],
            equation: r"S(\rho) = -\operatorname{tr}\rho\ln\rho \le \ln 2",
            duration: 14.0,
        },
        vec![
            param("tilt", "α", "Tilt from the top", "°", [0.0, 180.0, 5.0], 75.0),
            param("noise", "γ", "Noise", "1/s", [0.0, 1.0, 0.02], 0.2),
            param("turn", "ω", "Rate of turning", "rad/s", [0.0, 5.0, 0.1], 2.0),
        ],
        vec![
            defines("BlochSphere.blochPoint", "A pure state as a point on the sphere."),
            checks("BlochSphere.blochVecRaw_norm", "Pure states have length 1."),
            defines("MState.purity", "The trace of ρ²."),
            defines("Sᵥₙ", "The entropy of the state."),
            checks("Sᵥₙ_le_log_d", "It never exceeds ln 2 for one qubit."),
        ],
    )
}

struct Qubit {
    tilt: f64,
    noise: f64,
    turn: f64,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Qubit { tilt: p["tilt"].to_radians(), noise: p["noise"], turn: p["turn"] })
}

fn plogp(p: f64) -> f64 {
    if p > 0.0 { -p * p.ln() } else { 0.0 }
}

impl Qubit {
    fn arrow(&self, t: f64) -> [f64; 3] {
        let (s, c) = self.tilt.sin_cos();
        let (sw, cw) = (self.turn * t).sin_cos();
        let left = (-self.noise * t).exp();
        [s * left * cw, s * left * sw, c]
    }
    fn length(&self, t: f64) -> f64 {
        self.arrow(t).iter().map(|x| x * x).sum::<f64>().sqrt().min(1.0)
    }
    fn purity(&self, t: f64) -> f64 {
        0.5 * (1.0 + self.length(t).powi(2))
    }
    fn entropy(&self, t: f64) -> f64 {
        let r = self.length(t);
        plogp(0.5 * (1.0 + r)) + plogp(0.5 * (1.0 - r))
    }
}

impl Scene for Qubit {
    fn frame(&self, t: f64) -> Frame {
        let see = |p: [f64; 3]| project(p, 0.5, 0.35);
        let ring = |f: &dyn Fn(f64, f64) -> [f64; 3]| -> Vec<[f64; 2]> {
            (0..=72)
                .map(|i| (f64::from(i) * std::f64::consts::TAU / 72.0).sin_cos())
                .map(|(s, c)| see(f(s, c)))
                .collect()
        };
        let a = self.arrow(t);
        let tip = see(a);
        let trail = curve(0.0, t.max(1e-6), 260, |u| u).iter().map(|p| see(self.arrow(p[0]))).collect();
        let prims = vec![
            line(circle([0.0, 0.0], 1.0), Ink::Muted, 1.5),
            line(ring(&|s, c| [c, s, 0.0]), Ink::Faint, 1.5),
            line(ring(&|s, c| [c, 0.0, s]), Ink::Faint, 1.0),
            line(ring(&|s, c| [0.0, c, s]), Ink::Faint, 1.0),
            dashed(vec![see([0.0, 0.0, -1.0]), see([0.0, 0.0, 1.0])], Ink::Faint, 1.0),
            line(trail, Ink::Secondary, 1.5),
            arrow([0.0, 0.0], tip, Ink::Primary),
            disc(tip, 6.0, Ink::Primary),
            label([0.0, 1.08], "0", Ink::Text),
            label([0.0, -1.16], "1", Ink::Text),
        ];
        Frame {
            t,
            panels: vec![stage("Pure states are on the surface", [-1.3, -1.25, 1.3, 1.25], prims)],
            readouts: vec![
                readout("Chance to read 0", 50.0 * (1.0 + a[2]), "%"),
                readout("Length of the arrow", self.length(t), ""),
                readout("Purity", self.purity(t), ""),
                readout("Entropy", self.entropy(t), ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn(f64) -> f64| curve(0.0, 14.0, 200, f);
        vec![timeline(
            "What the qubit still knows",
            "value",
            vec![
                series("Purity", Ink::Primary, over(&|t| self.purity(t))),
                series("Entropy", Ink::Secondary, over(&|t| self.entropy(t))),
                series("ln 2", Ink::Muted, vec![[0.0, 2f64.ln()], [14.0, 2f64.ln()]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let start = (self.arrow(0.0).iter().map(|x| x * x).sum::<f64>().sqrt() - 1.0).abs();
        // Apply the noise as a channel on the density matrix, 1,000 small steps: with chance q the sign of the
        // off-diagonal entry flips, and the turn multiplies it by a phase.
        let (t, n) = (14.0, 1000);
        let dt = t / f64::from(n);
        let q = 0.5 * (1.0 - (-self.noise * dt).exp());
        let (s, c) = (self.turn * dt).sin_cos();
        let (top, mut off) = (0.5 * (1.0 + self.tilt.cos()), [0.5 * self.tilt.sin(), 0.0]);
        for _ in 0..n {
            let keep = (1.0 - q) - q;
            off = [keep * (c * off[0] - s * off[1]), keep * (s * off[0] + c * off[1])];
        }
        let square = top * top + (1.0 - top).powi(2) + 2.0 * (off[0] * off[0] + off[1] * off[1]);
        let most = (0..=140).map(|i| self.entropy(0.1 * f64::from(i)) - 2f64.ln()).fold(0.0, f64::max);
        vec![
            proved("The state starts on the surface", "BlochSphere.blochVecRaw_norm", start, 1e-14),
            proved("The entropy stays below ln 2", "Sᵥₙ_le_log_d", most, 1e-14),
            standard("Small steps of noise give the same purity", (square - self.purity(t)).abs(), 1e-11),
        ]
    }
}
