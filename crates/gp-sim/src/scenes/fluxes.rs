use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Prim, SceneSpec};
use std::f64::consts::TAU;

const NS: &str = "FTheory.SU5.FluxesFive";
const LAST: f64 = 10.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "three-families",
            title: "Counting families in string theory",
            domain: Domain::Particles,
            idea: "In F-theory, matter lives on curves in hidden dimensions. The flux through a curve counts how often each particle occurs.",
            explore: &[
                "You start with three down quarks and three lepton pairs, as in our world. Change one flux and the count is off.",
                "Set both hypercharge fluxes to zero. Quarks and leptons then come in equal numbers on every curve.",
                "Make a count negative. Mirror particles appear, drawn hollow, and nobody has seen any.",
            ],
            equation: r"\begin{gathered} n_D = M, \qquad n_L = M + N \\ \textstyle\sum n_D = \sum n_L = 3 \end{gathered}",
            duration: LAST,
        },
        vec![
            param("m1", "M₁", "Flux through curve 1", "", [-2.0, 4.0, 1.0], 1.0),
            param("n1", "N₁", "Hypercharge flux through curve 1", "", [-3.0, 3.0, 1.0], 2.0),
            param("m2", "M₂", "Flux through curve 2", "", [-2.0, 4.0, 1.0], 2.0),
            param("n2", "N₂", "Hypercharge flux through curve 2", "", [-3.0, 3.0, 1.0], -2.0),
        ],
        vec![
            defines("FTheory.SU5.Fluxes", "The two whole numbers M and N for a curve."),
            defines(&format!("{NS}.chiralIndicesOfD"), "M counts the down quarks of a curve."),
            defines(&format!("{NS}.chiralIndicesOfL"), "M + N counts its lepton pairs."),
            checks(
                &format!("{NS}.numChiralL_eq_sum_sub_numAntiChiralL"),
                "Particles are the sum minus the mirror ones.",
            ),
            defines(&format!("{NS}.NoExotics"), "Three of each, and no mirror particles."),
            checks(
                &format!("{NS}.chiralIndicesOfD_sum_eq_three_of_noExotics"),
                "Without mirror particles the fluxes add up to 3.",
            ),
        ],
    )
}

/// Two curves, each with M and N.
type Fluxes = [[i32; 2]; 2];

struct Curves {
    flux: Fluxes,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let whole = |id: &str| p[id].round() as i32;
    Box::new(Curves { flux: [[whole("m1"), whole("n1")], [whole("m2"), whole("n2")]] })
}

/// The counts of one curve: down quarks and lepton pairs.
fn counts([m, n]: [i32; 2]) -> [i32; 2] {
    [m, m + n]
}

/// Particles and mirror particles of kind `k`. PhysLib counts the mirror ones with a minus sign.
fn total(f: &Fluxes, k: usize) -> [i32; 2] {
    let all = f.map(|c| counts(c)[k]);
    [all.iter().filter(|c| **c >= 0).sum(), all.iter().filter(|c| **c < 0).sum()]
}

fn no_exotics(f: &Fluxes) -> bool {
    (0..2).all(|k| total(f, k) == [3, 0])
}

impl Scene for Curves {
    fn frame(&self, t: f64) -> Frame {
        let mut prims = vec![];
        for (i, flux) in self.flux.iter().enumerate() {
            let y = -2.6 * i as f64;
            prims.push(label([-3.2, y + 1.15], format!("curve {}", i + 1), Ink::Text));
            for (k, n) in counts(*flux).into_iter().enumerate() {
                let (c, ink) = ([-3.2 + 3.1 * k as f64, y], [Ink::Primary, Ink::Secondary][k]);
                // A wave that closes on itself, with one crest for each particle.
                let wave = (0..=180).map(|j| {
                    let a = TAU * f64::from(j) / 180.0;
                    let r = 0.62 + if n == 0 { 0.0 } else { 0.16 * (f64::from(n) * a - 1.5 * t).cos() };
                    [c[0] + r * a.cos(), c[1] + r * a.sin()]
                });
                let wave: Vec<_> = wave.collect();
                prims.push(line(circle(c, 0.62), Ink::Faint, 1.0));
                prims.push(if n < 0 { dashed(wave, Ink::Warm, 2.0) } else { line(wave, ink, 2.0) });
                for j in 0..n.abs() {
                    let at = [c[0] + 1.05 + 0.27 * f64::from(j % 4), y + 0.15 - 0.3 * f64::from(j / 4)];
                    prims.push(if n < 0 { line(circle(at, 0.09), Ink::Warm, 2.0) } else { disc(at, 6.0, ink) });
                }
            }
        }
        prims.push(label([-2.7, 1.75], "down quarks", Ink::Text));
        prims.push(label([0.4, 1.75], "lepton pairs", Ink::Text));
        let ([d, anti_d], [l, anti_l]) = (total(&self.flux, 0), total(&self.flux, 1));
        let bars = [
            (d, Ink::Primary, "quarks"),
            (-anti_d, Ink::Warm, "mirror"),
            (l, Ink::Secondary, "leptons"),
            (-anti_l, Ink::Warm, "mirror"),
        ];
        let top = f64::from(d.max(l).max(-anti_d).max(-anti_l).max(4)) + 1.0;
        let mut tally = vec![];
        for (i, (n, ink, name)) in bars.into_iter().enumerate() {
            let (x, h) = (i as f64, f64::from(n));
            tally.push(Prim::Area {
                pts: vec![[x + 0.15, 0.0], [x + 0.85, 0.0], [x + 0.85, h], [x + 0.15, h]],
                ink,
                alpha: 0.7,
            });
            tally.push(label([x + 0.5, -0.12 * top], name, Ink::Text));
        }
        tally.push(dashed(vec![[0.0, 3.0], [4.0, 3.0]], Ink::Text, 1.5));
        Frame {
            t,
            panels: vec![
                stage("One crest for each particle", [-4.4, -3.7, 2.4, 2.1], prims),
                graph("Our world has three and no mirrors", [0.0, -0.22 * top, 4.0, top], ["", "count"], tally),
            ],
            readouts: vec![
                readout("Down quarks", f64::from(d), ""),
                readout("Lepton pairs", f64::from(l), ""),
                readout("Mirror particles", f64::from(-anti_d - anti_l), ""),
                readout("Like our world, 1 for yes", f64::from(u8::from(no_exotics(&self.flux))), ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let [[m1, n1], second] = self.flux;
        let over = |k: usize| (-3..=3).map(|n| [f64::from(n), f64::from(total(&[[m1, n], second], k)[0])]).collect();
        vec![chart(
            "Hypercharge flux through curve 1 moves only the leptons",
            "N₁",
            "count",
            vec![
                series("Down quarks", Ink::Primary, over(0)),
                series("Lepton pairs", Ink::Secondary, over(1)),
                series("Your choice", Ink::Muted, vec![[f64::from(n1), 0.0], [f64::from(n1), 3.0]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Every setting of the four sliders.
        let (mut split, mut three) = (0, 0);
        for c in 0..49 * 49 {
            let (a, b) = (c % 49, c / 49);
            let f = [[a % 7 - 2, a / 7 - 3], [b % 7 - 2, b / 7 - 3]];
            let sums = [0, 1].map(|k| f.iter().map(|x| counts(*x)[k]).sum::<i32>());
            for (k, sum) in sums.iter().enumerate() {
                let [chiral, mirror] = total(&f, k);
                split = split.max((chiral - (sum - mirror)).abs());
            }
            if no_exotics(&f) {
                three = three.max((sums[0] - 3).abs());
            }
        }
        vec![
            proved(
                "Particles are the sum of the counts without the mirror ones",
                &format!("{NS}.numChiralL_eq_sum_sub_numAntiChiralL"),
                f64::from(split),
                0.0,
            ),
            proved(
                "All settings without mirror particles have a flux of 3",
                &format!("{NS}.chiralIndicesOfD_sum_eq_three_of_noExotics"),
                f64::from(three),
                0.0,
            ),
        ]
    }
}
