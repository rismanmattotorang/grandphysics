use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Prim, SceneSpec};

const LAST: f64 = 6.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "why-these-charges",
            title: "Why quarks have charges in thirds",
            domain: Domain::Particles,
            idea: "The charges in one family of particles look arbitrary. Change one of them and the theory contradicts itself.",
            explore: &[
                "Start from u = −4 and e = 6, in sixths. All four sums vanish. These are the charges of our world.",
                "Move u to 2. That works as well: it is the same world with up and down exchanged.",
                "Look for another dot on the curve. There is none, and a proof from number theory says so.",
            ],
            equation: r"6q^3+3u^3+3d^3+2\ell^3+e^3 = 0 \;\Rightarrow\; 6q+3u+3d+2\ell+e = 0",
            duration: LAST,
        },
        vec![
            param("u", "u", "Charge of the right-handed up quark", "1/6", [-10.0, 8.0, 1.0], -2.0),
            param("e", "e", "Charge of the right-handed electron", "1/6", [-2.0, 14.0, 1.0], 6.0),
        ],
        vec![
            defines("SMACCs.accSU2", "The sum for the weak force. It fixes the charge of the leptons."),
            defines("SMACCs.accSU3", "The sum for the strong force. It fixes the charge of the down quark."),
            defines("SMACCs.accCube", "The sum of the cubes, for the force of the charge itself."),
            defines("SMACCs.accGrav", "The sum of the charges, for gravity."),
            checks(
                "SM.SMNoGrav.One.accGravSatisfied",
                "Charges that are fractions and pass the first three pass the fourth for free.",
            ),
        ],
    )
}

/// How many particles of each kind share a charge: q, u, d, ℓ, e.
const COPIES: [i64; 5] = [6, 3, 3, 2, 1];
const NAMES: [&str; 5] = ["6 left quarks", "3 right up", "3 right down", "2 left leptons", "1 right electron"];

/// All charges over a common denominator `n`. The left-handed quarks have 1/6, which only sets the scale.
fn family(n: i64, u: i64, e: i64) -> [i64; 5] {
    [n, u, -2 * n - u, -3 * n, e]
}

fn sum(c: [i64; 5], power: u32) -> i64 {
    (0..5).map(|i| COPIES[i] * c[i].pow(power)).sum()
}

struct Charges {
    now: [i64; 5],
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Charges { now: family(1, p["u"].round() as i64, p["e"].round() as i64) })
}

/// The electron charge that makes the cubes cancel, in sixths.
fn curve_e(u: f64) -> f64 {
    (18.0 * (u + 1.0).powi(2) + 54.0).cbrt()
}

impl Scene for Charges {
    fn frame(&self, t: f64) -> Frame {
        // Each kind adds its cubes in turn, and the last stop is the sum.
        let shown = (t / (0.6 * LAST)).clamp(0.0, 1.0) * 5.0;
        let cubes: Vec<f64> = (0..5).map(|i| (COPIES[i] * self.now[i].pow(3)) as f64 / 216.0).collect();
        let mut at = 0.0;
        let mut steps = vec![];
        let mut reach: f64 = 1.0;
        for (i, c) in cubes.iter().enumerate() {
            let y = 5.0 - i as f64;
            let grow = (shown - i as f64).clamp(0.0, 1.0);
            let to = at + c * grow;
            if grow > 0.0 {
                let ink = if *c >= 0.0 { Ink::Primary } else { Ink::Secondary };
                steps.push(Prim::Area { pts: vec![[at, y], [to, y], [to, y + 0.6], [at, y + 0.6]], ink, alpha: 0.7 });
                steps.push(line(vec![[to, y], [to, y - 0.4]], Ink::Muted, 1.0));
            }
            at = to;
            reach = reach.max(at.abs());
        }
        let total: f64 = cubes
            .iter()
            .scan(0.0, |s: &mut f64, c| {
                *s += c;
                Some(s.abs())
            })
            .fold(1.0, f64::max);
        let reach = 1.15 * total.max(reach);
        for (i, name) in NAMES.iter().enumerate() {
            steps.push(label([-1.45 * reach, 5.3 - i as f64], *name, Ink::Text));
        }
        let fits = sum(self.now, 3) == 0;
        steps.push(line(vec![[0.0, -0.1], [0.0, 5.8]], Ink::Muted, 1.5));
        steps.push(disc([at, 0.35], 7.0, if fits { Ink::Primary } else { Ink::Warm }));
        steps.push(label([-1.45 * reach, 0.35], "sum", Ink::Text));
        let mut map = vec![
            line(vec![[-10.5, 6.0], [8.5, 6.0]], Ink::Secondary, 1.5),
            line(curve(-10.5, 8.5, 160, curve_e), Ink::Primary, 2.0),
        ];
        let grid = (-10..=8).flat_map(|u| (-2..=14).map(move |e| [f64::from(u), f64::from(e)])).collect();
        map.push(Prim::Dots { pts: grid, r: 1.5, ink: Ink::Muted });
        map.extend([-4.0, 2.0].map(|u| disc([u, 6.0], 8.0, Ink::Primary)));
        map.push(line(circle([self.now[1] as f64, self.now[4] as f64], 0.55), Ink::Text, 2.5));
        map.push(label([5.6, 4.9], "gravity: 0", Ink::Text));
        map.push(label([5.0, 13.0], "cubes: 0", Ink::Text));
        // The electric charge is this charge plus ½ or −½ for the two partners of a left-handed pair.
        let (q, l) = (self.now[0] as f64 / 6.0, self.now[3] as f64 / 6.0);
        let proton = 2.0 * (q + 0.5) + (q - 0.5);
        Frame {
            t,
            panels: vec![
                graph("Cubes of the charges, added up", [-1.95 * reach, -0.3, 1.1 * reach, 6.0], ["sum", ""], steps),
                graph(
                    "Every choice of two charges",
                    [-10.8, -2.6, 8.8, 14.8],
                    ["charge u (sixths)", "charge e (sixths)"],
                    map,
                )
                .square(),
            ],
            readouts: vec![
                readout("Sum of the cubes", sum(self.now, 3) as f64 / 216.0, ""),
                readout("Sum for gravity", sum(self.now, 1) as f64 / 6.0, ""),
                readout("Right-handed down quark", self.now[2] as f64 / 6.0, ""),
                readout("Proton and electron together", proton + l - 0.5, "e"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let e = self.now[4] as f64;
        let cubes = |u: f64| (e.powi(3) - curve_e(u).powi(3)) / 216.0;
        vec![chart(
            "Sum of the cubes for your electron",
            "charge u (sixths)",
            "sum",
            vec![
                series("Cubes", Ink::Primary, curve(-10.0, 8.0, 120, cubes)),
                series("Zero", Ink::Muted, vec![[-10.0, 0.0], [8.0, 0.0]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Whole numbers, so nothing is rounded: every fraction with a denominator up to 6 · 40 in the picture.
        let mut worst = 0.0f64;
        for n in 1..=40i64 {
            for u in -10 * n..=8 * n {
                // The cube root is the only candidate, and its neighbours cover the rounding.
                let near = (n as f64 * curve_e(u as f64 / n as f64)).round() as i64;
                for e in near - 1..=near + 1 {
                    let c = family(n, u, e);
                    if sum(c, 3) == 0 {
                        worst = worst.max((sum(c, 1) as f64 / n as f64).abs());
                    }
                }
            }
        }
        let c = self.now;
        let forces = (3 * c[0] + c[3]).abs() + (2 * c[0] + c[1] + c[2]).abs();
        vec![
            proved("Where the cubes cancel, gravity is content too", "SM.SMNoGrav.One.accGravSatisfied", worst, 0.0),
            standard("The sums for the weak and the strong force vanish", forces as f64, 0.0),
        ]
    }
}
