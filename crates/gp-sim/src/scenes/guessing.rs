use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "ProbabilisticTheory.State";
const SHOTS: usize = 600;
const LAST: f64 = 12.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "telling-states-apart",
            title: "Guess the state",
            domain: Domain::Quantum,
            idea: "Someone sends you one of two states. Unless they are opposite, no detector can always tell which.",
            explore: &[
                "Turn the detector to 0°. Now it is the best one, and it still makes mistakes.",
                "Spread the states to 180°. Every guess is right, as with an ordinary bit.",
                "Turn the detector to 90°. It sees no difference, and you may as well toss a coin.",
            ],
            equation: r"P_{\text{best}} = \tfrac12 + \tfrac14\,d(\omega_0,\omega_1)",
            duration: LAST,
        },
        vec![
            param("angle", "θ", "Angle between the states", "°", [0.0, 180.0, 5.0], 70.0),
            param("turn", "φ", "Detector away from the best", "°", [0.0, 90.0, 5.0], 35.0),
            param("pure", "r", "Purity of the source", "", [0.2, 1.0, 0.05], 1.0),
        ],
        vec![
            defines(&format!("{NS}.successProb"), "The chance that a yes-or-no test guesses right."),
            defines(&format!("{NS}.optimalSuccessProb"), "The best chance over all tests."),
            checks(&format!("{NS}.successProb_eq_add_advantage"), "A test adds its advantage to a blind guess."),
            checks(
                &format!("{NS}.optimalSuccessProb_half_half_eq"),
                "The best chance is ½ plus a quarter of the distance.",
            ),
            checks("MState.no_cloning", "Copies would help you to guess. No machine can make them."),
        ],
    )
}

struct Guessing {
    a: [f64; 2],
    b: [f64; 2],
    turn: f64,
    /// Which state was sent and whether the guess was right.
    shots: Vec<(bool, bool)>,
}

/// Chance of a click for the state `s`, with the detector at angle `d` from the upright.
fn click(s: [f64; 2], d: f64) -> f64 {
    0.5 * (1.0 + s[0] * d.sin() + s[1] * d.cos())
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let (half, r) = (0.5 * p["angle"].to_radians(), p["pure"]);
    // The states lie symmetric about the upright, so the best detector lies level.
    let (a, b) = ([r * half.sin(), r * half.cos()], [-r * half.sin(), r * half.cos()]);
    let turn = p["turn"].to_radians();
    let mut rng = Rng(53);
    let d = std::f64::consts::FRAC_PI_2 - turn;
    let shots = (0..SHOTS)
        .map(|_| {
            let first = rng.unit() < 0.5;
            let clicked = rng.unit() < click(if first { a } else { b }, d);
            (first, clicked == first)
        })
        .collect();
    Box::new(Guessing { a, b, turn, shots })
}

impl Guessing {
    /// Chance to be right, when both states are equally likely.
    fn success(&self, turn: f64) -> f64 {
        let d = std::f64::consts::FRAC_PI_2 - turn;
        0.5 * click(self.a, d) + 0.5 * (1.0 - click(self.b, d))
    }
    fn distance(&self) -> f64 {
        (self.a[0] - self.b[0]).hypot(self.a[1] - self.b[1])
    }
    fn best(&self) -> f64 {
        0.5 + 0.25 * self.distance()
    }
    fn share(&self, n: usize) -> f64 {
        self.shots[..n].iter().filter(|s| s.1).count() as f64 / n as f64
    }
}

impl Scene for Guessing {
    fn frame(&self, t: f64) -> Frame {
        let n = 1 + ((t / LAST * SHOTS as f64) as usize).min(SHOTS - 1);
        let (first, right) = self.shots[n - 1];
        let (s, c) = self.turn.sin_cos();
        let tip = if first { self.a } else { self.b };
        let mut prims = vec![
            line(circle([0.0, 0.0], 1.0), Ink::Muted, 1.5),
            // The detector clicks for states on its warm side.
            gp_scene::Prim::Area {
                pts: (-18..=18)
                    .map(|i| (self.turn + 5.0 * f64::from(i).to_radians()).sin_cos())
                    .map(|(s, c)| [c, s])
                    .collect(),
                ink: Ink::Warm,
                alpha: 0.12,
            },
            dashed(vec![[s, -c], [-s, c]], Ink::Muted, 1.0),
            arrow([0.0, 0.0], [1.15 * c, 1.15 * s], Ink::Warm),
            label([1.15 * c, 1.15 * s + 0.1], "detector", Ink::Text),
            arrow([0.0, 0.0], self.a, Ink::Primary),
            arrow([0.0, 0.0], self.b, Ink::Secondary),
            label([1.18 * self.a[0] + 0.06, 1.12 * self.a[1] + 0.04], "A", Ink::Text),
            label([1.18 * self.b[0] - 0.06, 1.12 * self.b[1] + 0.04], "B", Ink::Text),
            disc(tip, 8.0, if first { Ink::Primary } else { Ink::Secondary }),
        ];
        let sent = if first { "A" } else { "B" };
        prims.push(label(
            [0.0, -1.2],
            format!("{sent} came, guess {}", if right { "right" } else { "wrong" }),
            Ink::Text,
        ));
        let share = (1..=n).map(|k| [k as f64, 100.0 * self.share(k)]).collect();
        let level = |y: f64| vec![[0.0, 100.0 * y], [SHOTS as f64, 100.0 * y]];
        let tally = vec![
            dashed(level(0.5), Ink::Muted, 1.0),
            dashed(level(self.best()), Ink::Warm, 1.5),
            line(level(self.success(self.turn)), Ink::Faint, 2.0),
            line(share, Ink::Primary, 2.5),
            label([0.8 * SHOTS as f64, 100.0 * self.best() + 2.0], "best detector", Ink::Text),
            label([0.8 * SHOTS as f64, 46.0], "blind guess", Ink::Muted),
        ];
        Frame {
            t,
            panels: vec![
                stage("Shaded side: the detector says A", [-1.45, -1.35, 1.45, 1.35], prims),
                graph("Right guesses so far", [0.0, 35.0, SHOTS as f64, 108.0], ["guesses", "right (%)"], tally),
            ],
            readouts: vec![
                readout("Right so far", 100.0 * self.share(n), "%"),
                readout("This detector", 100.0 * self.success(self.turn), "%"),
                readout("Best detector", 100.0 * self.best(), "%"),
                readout("Distance of the states", self.distance(), ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = curve(0.0, 180.0, 120, |d| 100.0 * self.success(d.to_radians()));
        vec![chart(
            "Every position of the detector",
            "turn away from the best (°)",
            "right (%)",
            vec![
                series("Chance to be right", Ink::Primary, over),
                series("Best possible", Ink::Warm, vec![[0.0, 100.0 * self.best()], [180.0, 100.0 * self.best()]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Try every half degree, and the best position itself is one of them.
        let most = (0..720).map(|i| self.success((0.5 * f64::from(i)).to_radians())).fold(0.0, f64::max);
        let d = std::f64::consts::FRAC_PI_2 - self.turn;
        let advantage = 0.5 * click(self.a, d) - 0.5 * click(self.b, d);
        let p = self.success(self.turn);
        let error = (p * (1.0 - p) / SHOTS as f64).sqrt().max(1e-12);
        vec![
            proved(
                "No detector beats ½ plus a quarter of the distance",
                &format!("{NS}.optimalSuccessProb_half_half_eq"),
                (most - self.best()).abs(),
                1e-14,
            ),
            proved(
                "The detector adds its advantage",
                &format!("{NS}.successProb_eq_add_advantage"),
                (p - 0.5 - advantage).abs(),
                1e-15,
            ),
            standard("The guesses agree within 4 standard errors", (self.share(SHOTS) - p).abs() / error, 4.0),
        ]
    }
}
