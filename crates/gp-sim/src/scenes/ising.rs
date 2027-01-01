use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Prim, SceneSpec};

const NS: &str = "CondensedMatter.IsingModel";
const N: usize = 48;
const SWEEPS_PER_SECOND: f64 = 20.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "ising",
            title: "Ising magnet",
            domain: Domain::CondensedMatter,
            idea: "Each spin copies only its neighbours, yet below one temperature the whole sheet agrees.",
            explore: &[
                "Start from a random sheet at T = 1.5. Patches grow and swallow each other.",
                "Go to T = 2.27, the critical temperature. Patches of every size appear.",
                "Start ordered and heat past 2.5. The magnet forgets its direction.",
            ],
            equation: r"E = -J\sum_{\langle ij\rangle}\sigma_i\sigma_j - h\sum_i\sigma_i",
            duration: 20.0,
        },
        vec![
            param("temp", "T", "Temperature", "J", [1.0, 4.0, 0.01], 1.8),
            param("h", "h", "Outside field", "J", [-0.5, 0.5, 0.05], 0.0),
            choice("start", "Start", &["Random", "Ordered"]),
        ],
        vec![
            defines(&format!("{NS}.square"), "Spins on the square lattice with coupling J and field h."),
            defines(&format!("{NS}.energy"), "The energy of one arrangement of spins."),
            checks(&format!("{NS}.energy_reversal"), "Without a field, turning every spin over costs nothing."),
            checks(&format!("{NS}.abs_energy_le"), "No arrangement is further from zero than the aligned one."),
        ],
    )
}

type Sheet = Vec<i8>;

struct Ising {
    h: f64,
    temp: f64,
    sheets: Vec<Sheet>,
    /// `(energy, magnetization)` per spin, tracked flip by flip.
    log: Vec<[f64; 2]>,
}

fn neighbours(s: &Sheet, i: usize) -> i32 {
    let (x, y) = (i % N, i / N);
    let at = |x: usize, y: usize| i32::from(s[(y % N) * N + x % N]);
    at(x + 1, y) + at(x + N - 1, y) + at(x, y + 1) + at(x, y + N - 1)
}

/// The energy from scratch, on a sheet whose opposite edges meet.
fn energy(s: &Sheet, h: f64) -> f64 {
    let bonds: i32 = (0..N * N).map(|i| i32::from(s[i]) * neighbours(s, i)).sum();
    let spins: i32 = s.iter().map(|v| i32::from(*v)).sum();
    -0.5 * f64::from(bonds) - h * f64::from(spins)
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let (temp, h) = (p["temp"], p["h"]);
    let mut rng = Rng(3);
    let mut s: Sheet = (0..N * N).map(|_| if p["start"] > 0.5 || rng.unit() < 0.5 { 1 } else { -1 }).collect();
    let mut e = energy(&s, h);
    let mut m: f64 = s.iter().map(|v| f64::from(*v)).sum();
    let size = (N * N) as f64;
    let (mut sheets, mut log) = (vec![s.clone()], vec![[e / size, m / size]]);
    for _ in 0..(duration * SWEEPS_PER_SECOND) as usize {
        for _ in 0..N * N {
            let i = (rng.unit() * size) as usize;
            let cost = 2.0 * f64::from(s[i]) * (f64::from(neighbours(&s, i)) + h);
            if cost <= 0.0 || rng.unit() < (-cost / temp).exp() {
                s[i] = -s[i];
                e += cost;
                m += 2.0 * f64::from(s[i]);
            }
        }
        sheets.push(s.clone());
        log.push([e / size, m / size]);
    }
    Box::new(Ising { h, temp, sheets, log })
}

/// Onsager and Yang's magnetization of the infinite sheet without a field.
fn onsager(temp: f64) -> f64 {
    let s = (2.0 / temp).sinh();
    if s <= 1.0 { 0.0 } else { (1.0 - s.powi(-4)).powf(0.125) }
}

impl Scene for Ising {
    fn frame(&self, t: f64) -> Frame {
        let i = ((t * SWEEPS_PER_SECOND) as usize).min(self.sheets.len() - 1);
        let v = self.sheets[i].iter().map(|s| if *s > 0 { 88 } else { -72 }).collect();
        let sheet = Prim::Field { rect: [0.0, 0.0, 1.0, 1.0], nx: N, v, inks: [Ink::Primary, Ink::Secondary] };
        let [e, m] = self.log[i];
        Frame {
            t,
            panels: vec![stage("48 × 48 spins, blue up and amber down", [0.0, 0.0, 1.0, 1.0], vec![sheet])],
            readouts: vec![
                readout("Magnetization", m, ""),
                readout("Energy per spin", e, "J"),
                readout("Infinite sheet at rest", onsager(self.temp), ""),
                readout("Critical temperature", 2.0 / (1.0 + 2f64.sqrt()).ln(), "J"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let log = |k: usize| self.log.iter().enumerate().map(|(i, l)| [i as f64 / SWEEPS_PER_SECOND, l[k]]).collect();
        vec![
            timeline(
                "History",
                "per spin",
                vec![series("Magnetization", Ink::Primary, log(1)), series("Energy", Ink::Warm, log(0))],
            ),
            chart(
                "Onsager's exact result",
                "temperature",
                "magnetization",
                vec![
                    series("Infinite sheet", Ink::Tertiary, curve(1.0, 4.0, 300, onsager)),
                    series("Now", Ink::Muted, vec![[self.temp, 0.0], [self.temp, 1.0]]),
                ],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let size = (N * N) as f64;
        let last = &self.sheets[self.sheets.len() - 1];
        let turned: Sheet = last.iter().map(|s| -s).collect();
        let flip = (energy(last, 0.0) - energy(&turned, 0.0)).abs();
        let bound = 2.0 + self.h.abs();
        let excess = self.log.iter().map(|l| (l[0].abs() - bound).max(0.0)).fold(0.0, f64::max);
        let ledger = (energy(last, self.h) / size - self.log[self.log.len() - 1][0]).abs();
        vec![
            proved("Turning every spin keeps the energy", &format!("{NS}.energy_reversal"), flip, 0.0),
            proved("Energy stays within its bound", &format!("{NS}.abs_energy_le"), excess, 1e-12),
            standard("Costs of all flips add up to the energy", ledger, 1e-9),
        ]
    }
}
