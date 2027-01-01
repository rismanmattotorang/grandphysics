use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::{PI, TAU};

const NS: &str = "CondensedMatter.TightBindingChain";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "tight-binding",
            title: "Tight-binding chain",
            domain: Domain::CondensedMatter,
            idea: "Let electrons hop between atoms and their sharp levels spread into a band.",
            explore: &[
                "Raise the hopping. The band gets wider, by exactly 4t.",
                "Move the wave number to the middle of the band, where the electron moves fastest.",
                "Use few atoms. The band breaks up into separate levels.",
            ],
            equation: r"E(k) = E_0 - 2t\cos(ka)",
            duration: 12.0,
        },
        vec![
            param("n", "N", "Atoms in the ring", "", [4.0, 40.0, 1.0], 16.0),
            param("hop", "t", "Hopping", "eV", [0.1, 2.0, 0.05], 1.0),
            param("e0", "E₀", "Site energy", "eV", [-2.0, 2.0, 0.1], 0.0),
            param("q", "q", "Wave number index", "", [0.0, 39.0, 1.0], 2.0),
        ],
        vec![
            defines(&format!("{NS}.energyEigenvalue"), "E(k) = E₀ − 2t cos(ka)."),
            defines(&format!("{NS}.energyEigenstate"), "The phase advances by ka from atom to atom."),
            checks(&format!("{NS}.hamiltonian_energyEigenstate"), "Hψₖ = E(k)ψₖ."),
        ],
    )
}

struct Chain {
    n: usize,
    hop: f64,
    e0: f64,
    q: usize,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let n = p["n"] as usize;
    Box::new(Chain { n, hop: p["hop"], e0: p["e0"], q: p["q"] as usize % n })
}

impl Chain {
    fn ka(&self, q: usize) -> f64 {
        TAU * q as f64 / self.n as f64
    }
    fn energy(&self, ka: f64) -> f64 {
        self.e0 - 2.0 * self.hop * ka.cos()
    }
    /// Wave number folded into (−π, π].
    fn folded(ka: f64) -> f64 {
        if ka > PI + 1e-12 { ka - TAU } else { ka }
    }
}

impl Scene for Chain {
    fn frame(&self, t: f64) -> Frame {
        let ka = self.ka(self.q);
        let phase = |x: f64| ka * x - self.energy(ka) * t;
        let last = (self.n - 1) as f64;
        let mut prims = vec![line(vec![[-0.5, 0.0], [last + 0.5, 0.0]], Ink::Faint, 1.0)];
        for i in 0..self.n {
            let a = phase(i as f64);
            prims.push(arrow([i as f64, 0.0], [i as f64, a.cos()], Ink::Secondary));
        }
        prims.push(dashed(curve(0.0, last, 300, |x| phase(x).cos()), Ink::Muted, 1.0));
        prims.push(gp_scene::Prim::Dots {
            pts: (0..self.n).map(|i| [i as f64, 0.0]).collect(),
            r: 6.0,
            ink: Ink::Primary,
        });
        let (lo, hi) = (self.e0 - 2.4 * self.hop, self.e0 + 2.4 * self.hop);
        let here = [Self::folded(ka), self.energy(ka)];
        Frame {
            t,
            panels: vec![
                graph("Wave along the chain", [-0.7, -1.3, last + 0.7, 1.3], ["atom", "real part of ψ"], prims),
                graph(
                    "Energy band",
                    [-PI, lo, PI, hi],
                    ["wave number × spacing", "energy (eV)"],
                    vec![
                        line(curve(-PI, PI, 200, |k| self.energy(k)), Ink::Muted, 1.5),
                        gp_scene::Prim::Dots {
                            pts: (0..self.n).map(|q| self.ka(q)).map(|k| [Self::folded(k), self.energy(k)]).collect(),
                            r: 3.5,
                            ink: Ink::Secondary,
                        },
                        disc(here, 7.0, Ink::Primary),
                    ],
                ),
            ],
            readouts: vec![
                readout("Energy", here[1], "eV"),
                readout("Band width", 4.0 * self.hop, "eV"),
                readout("Group velocity", 2.0 * self.hop * ka.sin(), "a·eV/ħ"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let bins = 48;
        let w = 4.0 * self.hop / f64::from(bins);
        let mut count = vec![0.0; bins as usize];
        let samples = 24_000;
        for i in 0..samples {
            let e = self.energy(TAU * (f64::from(i) + 0.5) / f64::from(samples));
            let b = ((e - self.e0 + 2.0 * self.hop) / w) as usize;
            count[b.min(bins as usize - 1)] += 1.0 / (f64::from(samples) * w);
        }
        let pts =
            count.iter().enumerate().map(|(i, c)| [self.e0 - 2.0 * self.hop + (i as f64 + 0.5) * w, *c]).collect();
        vec![chart(
            "Density of states",
            "energy (eV)",
            "states per atom per eV",
            vec![series("Infinite chain", Ink::Secondary, pts)],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let worst = (0..self.n)
            .map(|q| {
                let ka = self.ka(q);
                let psi = |i: usize| (ka * (i % self.n) as f64).sin_cos();
                (0..self.n)
                    .map(|i| {
                        let (c, l, r) = (psi(i), psi(i + self.n - 1), psi(i + 1));
                        let e = self.energy(ka);
                        let re = self.e0 * c.1 - self.hop * (l.1 + r.1) - e * c.1;
                        let im = self.e0 * c.0 - self.hop * (l.0 + r.0) - e * c.0;
                        re.hypot(im)
                    })
                    .fold(0.0, f64::max)
            })
            .fold(0.0, f64::max);
        vec![proved(
            "Waves are energy eigenstates",
            &format!("{NS}.hamiltonian_energyEigenstate"),
            worst / self.hop,
            1e-9,
        )]
    }
}
