use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::TAU;

const NS: &str = "LatticeQFT.OpenSquareLattice";
/// Plaquettes along each side.
const N: usize = 8;
const S: usize = N + 1;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "lattice-gauge",
            title: "What gauge freedom leaves alone",
            domain: Domain::Particles,
            idea: "Turn the needles at every crossing as you like. What you get by walking around a square does not change.",
            explore: &[
                "Watch the needles move and the squares keep their color. Only the squares are physics.",
                "Change one link instead. Exactly the two squares beside it change.",
                "Calm the field. Without twists every square is empty, however the needles turn.",
            ],
            equation: r"W_p = e^{i(\alpha_1+\alpha_2-\alpha_3-\alpha_4)}",
            duration: 12.0,
        },
        vec![
            choice("what", "What moves", &["The gauge at every crossing", "One link"]),
            param("field", "σ", "Strength of the field", "", [0.0, 1.0, 0.05], 0.4),
            param("swing", "λ", "How far it moves", "", [0.0, 3.0, 0.1], 1.5),
        ],
        vec![
            defines(NS, "Crossings, links and squares of a flat lattice."),
            defines(&format!("{NS}.plaquetteCurl"), "The sum of the four angles around a square."),
            checks(&format!("{NS}.plaquetteCurl_siteGradient"), "A change of gauge adds nothing to it."),
            checks(&format!("{NS}.plaquetteWilsonLoop_gauge_invariant"), "So no square can notice the gauge."),
        ],
    )
}

/// Angles on the links: `x[j][i]` goes right from crossing (i, j), and `y[j][i]` goes up.
#[derive(Clone)]
struct Links {
    x: [[f64; S]; S],
    y: [[f64; S]; S],
}

struct Gauge {
    one_link: bool,
    swing: f64,
    links: Links,
    sites: [[f64; S]; S],
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let mut rng = Rng(41);
    let mut fill = |scale: f64| std::array::from_fn(|_| std::array::from_fn(|_| scale * rng.normal()));
    let links = Links { x: fill(p["field"]), y: fill(p["field"]) };
    Box::new(Gauge { one_link: p["what"] == 1.0, swing: p["swing"], links, sites: fill(1.0) })
}

impl Gauge {
    fn at(&self, t: f64) -> Links {
        let mut now = self.links.clone();
        if self.one_link {
            now.x[N / 2][N / 2 - 1] += self.swing * (TAU * t / 6.0).sin();
            return now;
        }
        let turn = |i: usize, j: usize| self.swing * self.sites[j][i] * (TAU * t / 6.0 + 2.0 * self.sites[i][j]).sin();
        for j in 0..S {
            for i in 0..S {
                if i < N {
                    now.x[j][i] += turn(i + 1, j) - turn(i, j);
                }
                if j < N {
                    now.y[j][i] += turn(i, j + 1) - turn(i, j);
                }
            }
        }
        now
    }
    fn curl(l: &Links, i: usize, j: usize) -> f64 {
        l.x[j][i] + l.y[j][i + 1] - l.x[j + 1][i] - l.y[j][i]
    }
    fn mean(l: &Links) -> f64 {
        (0..N * N).map(|k| Self::curl(l, k % N, k / N).cos()).sum::<f64>() / (N * N) as f64
    }
    /// Largest change of any square since the start.
    fn change(&self, l: &Links) -> f64 {
        (0..N * N)
            .map(|k| (Self::curl(l, k % N, k / N) - Self::curl(&self.links, k % N, k / N)).abs())
            .fold(0.0, f64::max)
    }
}

impl Scene for Gauge {
    fn frame(&self, t: f64) -> Frame {
        let l = self.at(t);
        let size = N as f64;
        let mut prims: Vec<_> = (0..N * N)
            .map(|k| {
                let twist = Self::curl(&l, k % N, k / N).sin();
                let (x, y) = ((k % N) as f64, (k / N) as f64);
                gp_scene::Prim::Area {
                    pts: vec![[x, y], [x + 1.0, y], [x + 1.0, y + 1.0], [x, y + 1.0]],
                    ink: if twist > 0.0 { Ink::Primary } else { Ink::Secondary },
                    alpha: 0.75 * twist.abs(),
                }
            })
            .collect();
        let mut needle = |x: f64, y: f64, a: f64, ink| {
            let (s, c) = a.sin_cos();
            prims.push(arrow([x - 0.26 * c, y - 0.26 * s], [x + 0.26 * c, y + 0.26 * s], ink));
        };
        for j in 0..S {
            for i in 0..S {
                let (x, y) = (i as f64, j as f64);
                let chosen = self.one_link && (i, j) == (N / 2 - 1, N / 2);
                if i < N {
                    needle(x + 0.5, y, l.x[j][i], if chosen { Ink::Warm } else { Ink::Text });
                }
                if j < N {
                    needle(x, y + 0.5, l.y[j][i], Ink::Text);
                }
            }
        }
        Frame {
            t,
            panels: vec![stage(
                "Needles are angles on links. Color is the twist of a square.",
                [-0.5, -0.5, size + 0.5, size + 0.5],
                prims,
            )],
            readouts: vec![
                readout("Average over squares", Self::mean(&l), ""),
                readout("Largest change of a square", self.change(&l), "rad"),
                readout("One link", l.x[N / 2][N / 2 - 1], "rad"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn(&Links) -> f64| curve(0.0, 12.0, 120, |t| f(&self.at(t)));
        vec![timeline(
            "One link and all squares",
            "value",
            vec![
                series("Angle of one link", Ink::Warm, over(&|l| l.x[N / 2][N / 2 - 1])),
                series("Average over squares", Ink::Primary, over(&|l| Self::mean(l))),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // The law speaks about the gauge, so it is tested with the gauge moving in both settings.
        let free = Gauge { one_link: false, swing: self.swing, links: self.links.clone(), sites: self.sites };
        let times = || (0..=24).map(|i| 0.5 * f64::from(i));
        let worst = times().map(|t| free.change(&free.at(t))).fold(0.0, f64::max);
        let mean = times().map(|t| (Self::mean(&free.at(t)) - Self::mean(&free.links)).abs()).fold(0.0, f64::max);
        let mut laws = vec![
            proved("A change of gauge twists no square", &format!("{NS}.plaquetteCurl_siteGradient"), worst, 1e-13),
            proved(
                "The average over squares keeps its value",
                &format!("{NS}.plaquetteWilsonLoop_gauge_invariant"),
                mean,
                1e-13,
            ),
        ];
        if self.one_link {
            let l = self.at(1.5);
            let moved = (0..N * N)
                .filter(|k| (Self::curl(&l, k % N, k / N) - Self::curl(&self.links, k % N, k / N)).abs() > 1e-12)
                .count();
            let want = if self.swing > 0.0 { 2.0 } else { 0.0 };
            laws.push(standard("One link touches two squares", (moved as f64 - want).abs(), 0.0));
        }
        laws
    }
}
