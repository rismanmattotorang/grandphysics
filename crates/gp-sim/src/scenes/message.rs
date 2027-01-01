use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const WIDE: usize = 40;
const TALL: usize = 25;
const TOSSES: usize = WIDE * TALL;
const LAST: f64 = 12.0;
/// Tosses packed into one code word.
const BLOCK: u32 = 8;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "size-of-a-message",
            title: "How long must a message be?",
            domain: Domain::Thermal,
            idea: "A result that you expect tells you little. Entropy counts what is left to say.",
            explore: &[
                "Set the coin to ½. Every toss is a surprise, and no code can shorten the message.",
                "Set it to 0.95. Almost every toss says what you knew, and the code needs under a third of the space.",
                "Watch the average surprise. It settles on the entropy of the coin.",
            ],
            equation: r"H = -\sum_x p(x)\log_2 p(x)",
            duration: LAST,
        },
        vec![param("p", "p", "Chance of heads", "", [0.02, 0.98, 0.01], 0.85)],
        vec![
            defines("Hₛ", "Shannon entropy. PhysLib uses ln, the picture counts bits."),
            checks("Hₛ_eq_expect_val", "It is the average of −ln p over the results."),
            checks("Hₛ_coin", "For a coin it is the binary entropy."),
            checks("Hₛ_le_log_d", "No distribution over d results has more than ln d."),
            defines("ProbDistribution.coin", "A coin with a given chance."),
        ],
    )
}

struct Message {
    p: f64,
    heads: Vec<bool>,
    /// Average surprise in bits after each toss.
    mean: Vec<f64>,
    /// Bits for each toss with a Huffman code over blocks.
    code: f64,
}

fn entropy(p: f64) -> f64 {
    -p * p.log2() - (1.0 - p) * (1.0 - p).log2()
}

/// Chance of one block, given how many heads it has.
fn block(p: f64, word: u32) -> f64 {
    let k = word.count_ones() as i32;
    p.powi(k) * (1.0 - p).powi(BLOCK as i32 - k)
}

/// Mean length of Huffman's code: each merge of the two least likely words adds one bit to both.
fn huffman(mut chance: Vec<f64>) -> f64 {
    let mut length = 0.0;
    while chance.len() > 1 {
        chance.sort_by(|a, b| b.total_cmp(a));
        let (a, b) = (chance.pop().unwrap_or(0.0), chance.pop().unwrap_or(0.0));
        length += a + b;
        chance.push(a + b);
    }
    length
}

pub fn open(params: &Params, _: f64) -> Box<dyn Scene> {
    let p = params["p"];
    let mut rng = Rng(71);
    let heads: Vec<bool> = (0..TOSSES).map(|_| rng.unit() < p).collect();
    let mut sum = 0.0;
    let mean = heads.iter().enumerate().map(|(i, h)| {
        sum -= if *h { p.log2() } else { (1.0 - p).log2() };
        sum / (i + 1) as f64
    });
    let mean = mean.collect();
    let code = huffman((0..1 << BLOCK).map(|w| block(p, w)).collect()) / f64::from(BLOCK);
    Box::new(Message { p, heads, mean, code })
}

impl Scene for Message {
    fn frame(&self, t: f64) -> Frame {
        let n = 1 + ((t / (0.9 * LAST) * TOSSES as f64) as usize).min(TOSSES - 1);
        let (mut up, mut down) = (vec![], vec![]);
        for (i, h) in self.heads[..n].iter().enumerate() {
            let at = [(i % WIDE) as f64, (TALL - 1 - i / WIDE) as f64];
            if *h { up.push(at) } else { down.push(at) }
        }
        let h = entropy(self.p);
        // The same message as bars: as tossed, as coded, and the limit.
        let share = n as f64 / TOSSES as f64;
        let mut bars = vec![];
        for (k, (bits, name, ink)) in [
            (1.0, "one bit for each toss", Ink::Muted),
            (self.code, "with a code", Ink::Primary),
            (h, "entropy", Ink::Secondary),
        ]
        .into_iter()
        .enumerate()
        {
            let (y, x) = (2.0 - k as f64, TOSSES as f64 * share * bits);
            bars.push(gp_scene::Prim::Area {
                pts: vec![[0.0, y], [x, y], [x, y + 0.5], [0.0, y + 0.5]],
                ink,
                alpha: 0.6,
            });
            bars.push(label([190.0, y + 0.62], format!("{name}: {x:.0}"), Ink::Text));
        }
        Frame {
            t,
            panels: vec![
                stage(
                    "Each dot is one toss. Tails stand out.",
                    [-1.5, -1.5, WIDE as f64 + 0.5, TALL as f64 + 0.5],
                    vec![
                        gp_scene::Prim::Dots { pts: up, r: 2.5, ink: Ink::Primary },
                        gp_scene::Prim::Dots { pts: down, r: 4.5, ink: Ink::Secondary },
                    ],
                ),
                graph(
                    "Bits to send what was tossed so far",
                    [0.0, -0.2, 1.05 * TOSSES as f64, 3.0],
                    ["bits", ""],
                    bars,
                ),
            ],
            readouts: vec![
                readout("Entropy of a toss", h, "bit"),
                readout("Average surprise so far", self.mean[n - 1], "bit"),
                readout("Length with a code", self.code, "bit"),
                readout("Space saved", 100.0 * (1.0 - self.code), "%"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let time = |i: usize| 0.9 * LAST * i as f64 / TOSSES as f64;
        vec![
            timeline(
                "Average surprise",
                "bit",
                vec![
                    series(
                        "Tosses",
                        Ink::Primary,
                        self.mean.iter().enumerate().step_by(4).map(|(i, m)| [time(i), *m]).collect(),
                    ),
                    series("Entropy", Ink::Secondary, vec![[0.0, entropy(self.p)], [LAST, entropy(self.p)]]),
                ],
            ),
            chart(
                "Entropy of every coin",
                "chance of heads",
                "bit",
                vec![
                    series("Entropy", Ink::Secondary, curve(0.002, 0.998, 160, entropy)),
                    series("This coin", Ink::Muted, vec![[self.p, 0.0], [self.p, 1.0]]),
                ],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let h = entropy(self.p);
        // All 256 blocks: the mean surprise of a block is that of its tosses added up.
        let all: Vec<f64> = (0..1 << BLOCK).map(|w| block(self.p, w)).collect();
        let surprise: f64 = all.iter().map(|q| -q * q.log2()).sum();
        let most = (1..1000).map(|i| entropy(f64::from(i) / 1000.0) - 1.0).fold(0.0, f64::max);
        let (a, b) = (-self.p.log2(), -(1.0 - self.p).log2());
        let error = ((self.p * (1.0 - self.p)).sqrt() * (a - b).abs() / (TOSSES as f64).sqrt()).max(1e-12);
        let missed = (h - self.code).max(self.code - h - 1.0 / f64::from(BLOCK)).max(0.0);
        vec![
            proved(
                "Eight tosses surprise eight times as much as one",
                "Hₛ_eq_expect_val",
                (surprise / f64::from(BLOCK) - h).abs(),
                1e-13,
            ),
            proved("No coin has more than one bit", "Hₛ_le_log_d", most, 1e-14),
            standard("The code stays between the entropy and ⅛ bit more", missed, 1e-13),
            standard("The tosses agree within 4 standard errors", (self.mean[TOSSES - 1] - h).abs() / error, 4.0),
        ]
    }
}
