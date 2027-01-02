use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::PI;

const NS: &str = "QuantumMechanics.HydrogenAtom";
const DOTS: usize = 2400;
/// Ionization energy of hydrogen in eV.
const RYDBERG: f64 = 13.605_693;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "hydrogen",
            title: "Hydrogen atom",
            domain: Domain::Quantum,
            idea: "You never see the electron move. Measure it again and again, and a shape appears.",
            explore: &[
                "Go from level 1 to level 2. The atom grows four times, and a quarter of the binding is left.",
                "At level 3 change the shape. The energy stays the same, although the picture is another one.",
                "Count the empty rings. Each step of the level adds one.",
            ],
            equation: r"E_n = -\frac{m k^2}{2\hbar^2 n^2}",
            duration: 12.0,
        },
        vec![
            param("n", "n", "Level", "", [1.0, 5.0, 1.0], 2.0),
            param("l", "ℓ", "Shape, at most n − 1", "", [0.0, 4.0, 1.0], 1.0),
        ],
        vec![
            defines(NS, "One charge bound to another."),
            checks(&format!("{NS}.energyLevel_eq"), "The energy is −R/n², whatever the shape."),
            checks(&format!("{NS}.transitionEnergy_eq"), "The light of a jump carries the difference."),
            defines("PhyslibAlpha.Hydrogen.radialFactor", "A polynomial times an exponential, as drawn on the right."),
            defines("PhyslibAlpha.Hydrogen.bohrRadius", "The unit of length, 0.053 nm."),
        ],
    )
}

struct Atom {
    n: u32,
    l: u32,
    dots: Vec<[f64; 2]>,
    /// True distance of each dot. The picture shows a projection.
    far: Vec<f64>,
}

/// Laguerre polynomial of degree `k` and order `a`.
fn laguerre(k: u32, a: f64, x: f64) -> f64 {
    let (mut p, mut q) = (1.0, 0.0);
    for i in 0..k {
        let i = f64::from(i);
        (p, q) = (((2.0 * i + 1.0 + a - x) * p - (i + a) * q) / (i + 1.0), p);
    }
    p
}

/// Legendre polynomial of degree `l`.
fn legendre(l: u32, x: f64) -> f64 {
    let (mut p, mut q) = (1.0, 0.0);
    for i in 0..l {
        let i = f64::from(i);
        (p, q) = (((2.0 * i + 1.0) * x * p - i * q) / (i + 1.0), p);
    }
    p
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let n = p["n"] as u32;
    let mut atom = Atom { n, l: (p["l"] as u32).min(n - 1), dots: vec![], far: vec![] };
    // Draw the distance by inverting its summed distribution, then the angle by rejection.
    let steps = 2000;
    let h = atom.reach() / f64::from(steps);
    let mut sum = vec![0.0];
    for i in 0..steps {
        sum.push(sum[i as usize] + atom.shell((f64::from(i) + 0.5) * h));
    }
    let mut rng = Rng(23);
    while atom.dots.len() < DOTS {
        let u = rng.unit() * sum[steps as usize];
        let r = (sum.partition_point(|s| *s < u) as f64 - rng.unit()) * h;
        let x = loop {
            let x = 2.0 * rng.unit() - 1.0;
            if rng.unit() < legendre(atom.l, x).powi(2) {
                break x;
            }
        };
        let turn = (2.0 * PI * rng.unit()).cos();
        atom.far.push(r);
        atom.dots.push([r * (1.0 - x * x).sqrt() * turn, r * x]);
    }
    Box::new(atom)
}

impl Atom {
    /// A distance, in Bohr radii, beyond which less than one part in 10⁷ is left.
    fn reach(&self) -> f64 {
        let n = f64::from(self.n);
        2.5 * n * n + 10.0 * n
    }
    /// The radial wave function with total probability 1.
    fn radial(&self, r: f64) -> f64 {
        let (n, l) = (f64::from(self.n), self.l);
        let u = 2.0 * r / n;
        // (n + l)! / (n − l − 1)!
        let ratio: f64 = (self.n - l..=self.n + l).map(f64::from).product();
        ((2.0 / n).powi(3) / (2.0 * n * ratio)).sqrt()
            * (-0.5 * u).exp()
            * u.powi(l as i32)
            * laguerre(self.n - l - 1, f64::from(2 * l + 1), u)
    }
    /// Probability per unit of distance.
    fn shell(&self, r: f64) -> f64 {
        (r * self.radial(r)).powi(2)
    }
    fn energy(&self) -> f64 {
        -RYDBERG / f64::from(self.n * self.n)
    }
    fn mean(&self) -> f64 {
        0.5 * f64::from(3 * self.n * self.n - self.l * (self.l + 1))
    }
    /// Simpson's rule over all distances.
    fn integral(&self, f: impl Fn(f64) -> f64) -> f64 {
        let n = 6000;
        let h = 1.6 * self.reach() / f64::from(n);
        let weight = |i: i32| if i == 0 || i == n { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
        (0..=n).map(|i| weight(i) * f(f64::from(i) * h)).sum::<f64>() * h / 3.0
    }
}

impl Scene for Atom {
    fn frame(&self, t: f64) -> Frame {
        let w = 1.25 * f64::from(self.n * self.n) + 4.0 * f64::from(self.n);
        let seen = ((t / 8.0).min(1.0).powi(2) * DOTS as f64) as usize;
        let mut cloud = vec![
            gp_scene::Prim::Dots { pts: self.dots[..seen].to_vec(), r: 1.6, ink: Ink::Primary },
            disc([0.0, 0.0], 4.0, Ink::Warm),
        ];
        if let Some(last) = seen.checked_sub(1) {
            cloud.push(disc(self.dots[last], 5.0, Ink::Secondary));
        }
        let top = 1.6 * w;
        let high = (0..200).map(|i| self.shell(top * f64::from(i) / 200.0)).fold(0.0, f64::max);
        let mean = self.mean();
        let mut radial = vec![
            line(curve(0.0, top, 240, |r| self.shell(r)), Ink::Secondary, 2.5),
            dashed(vec![[mean, 0.0], [mean, 1.05 * high]], Ink::Warm, 1.5),
            label([mean, 1.1 * high], "mean", Ink::Text),
        ];
        // The measurements so far, counted by distance.
        let (bins, wide) = (36, top / 36.0);
        let mut count = vec![0.0; bins];
        for r in &self.far[..seen] {
            if let Some(c) = count.get_mut((r / wide) as usize) {
                *c += 1.0 / (seen as f64 * wide);
            }
        }
        for (k, c) in count.into_iter().enumerate().filter(|(_, c)| *c > 0.0) {
            let (x, y) = (k as f64 * wide, c.min(1.2 * high));
            radial.push(gp_scene::Prim::Area {
                pts: vec![[x, 0.0], [x + 0.92 * wide, 0.0], [x + 0.92 * wide, y], [x, y]],
                ink: Ink::Primary,
                alpha: 0.4,
            });
        }
        Frame {
            t,
            panels: vec![
                stage("Each dot is one measurement", [-w, -w, w, w], cloud),
                graph(
                    "Where it is found",
                    [0.0, 0.0, top, 1.2 * high],
                    ["distance (Bohr radii)", "probability"],
                    radial,
                ),
            ],
            readouts: vec![
                readout("Energy", self.energy(), "eV"),
                readout("Mean distance", mean, "a₀"),
                readout("Empty rings", f64::from(self.n - self.l - 1), ""),
                readout("Measurements", seen as f64, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let level = |n: u32| -RYDBERG / f64::from(n * n);
        vec![chart(
            "Energy levels",
            "level",
            "energy (eV)",
            vec![
                series("All levels", Ink::Primary, (1..=5).map(|n| [f64::from(n), level(n)]).collect()),
                series("Now", Ink::Secondary, vec![[f64::from(self.n), -14.0], [f64::from(self.n), 0.0]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // The energy of the drawn function: motion plus attraction, in units of two Rydberg.
        let (l, h) = (f64::from(self.l), 1e-4);
        let motion = self.integral(|r| {
            let slope = (self.radial(r + h) - self.radial(r - h)) / (2.0 * h);
            0.5 * ((r * slope).powi(2) + l * (l + 1.0) * self.radial(r).powi(2))
        });
        let pull = self.integral(|r| r * self.radial(r).powi(2));
        let energy = ((motion - pull) * 2.0 * RYDBERG / self.energy() - 1.0).abs();
        let (n, l2) = (f64::from(self.n * self.n), f64::from(self.l * (self.l + 1)));
        let spread = 0.5 * (n * (n + 2.0) - l2 * l2).sqrt();
        let got = self.far.iter().sum::<f64>() / DOTS as f64;
        vec![
            standard("The electron is somewhere", (self.integral(|r| self.shell(r)) - 1.0).abs(), 1e-6),
            proved("Motion and attraction add up to −R/n²", &format!("{NS}.energyLevel_eq"), energy, 1e-5),
            standard(
                "The curve has the stated mean",
                (self.integral(|r| r * self.shell(r)) / self.mean() - 1.0).abs(),
                1e-6,
            ),
            standard(
                "The measurements agree within 4 standard errors",
                (got - self.mean()).abs() / (spread / (DOTS as f64).sqrt()),
                4.0,
            ),
        ]
    }
}
