use crate::{Scene, integrate::rk4, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const G: f64 = 9.81;
const LAST: f64 = 8.0;
/// The ball leaves the hand this high above the floor.
const HAND: f64 = 1.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "two-observers",
            title: "One throw, two observers",
            domain: Domain::Mechanics,
            idea: "On the wagon the ball goes straight up. From the platform it flies in an arc. Both are right.",
            explore: &[
                "Make the wagon faster. The arc gets longer, and the ball still lands in the hand.",
                "Stop the wagon. Both pictures agree.",
                "Throw backwards as fast as the wagon rolls. On the platform the ball goes straight up.",
            ],
            equation: r"x' = x + V\,t,\qquad t' = t",
            duration: LAST,
        },
        vec![
            param("wagon", "V", "Speed of the wagon", "m/s", [0.0, 6.0, 0.5], 3.0),
            param("up", "u", "Throw upwards", "m/s", [3.0, 8.0, 0.25], 6.0),
            param("along", "w", "Throw forwards", "m/s", [-3.0, 3.0, 0.5], 0.0),
        ],
        vec![
            defines("GalileanGroup.act", "How the coordinates of an event change between two observers."),
            checks("GalileanGroup.actSpace_apply", "The place shifts by velocity times time."),
            checks("GalileanGroup.inv_velocity", "Going back needs the opposite velocity."),
            checks(
                "ClassicalMechanics.ReferenceFrame.coordChange_eq_galileanChange_smul",
                "Any two observers that move steadily are related in this way.",
            ),
        ],
    )
}

struct Throw {
    wagon: f64,
    up: f64,
    along: f64,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Throw { wagon: p["wagon"], up: p["up"], along: p["along"] })
}

impl Throw {
    /// Time in the air until the ball is back at the height of the hand.
    fn air(&self) -> f64 {
        2.0 * self.up / G
    }
    /// Place and velocity on the wagon, `s` after a throw.
    fn ball(&self, s: f64) -> [f64; 4] {
        [self.along * s, HAND + self.up * s - 0.5 * G * s * s, self.along, self.up - G * s]
    }
    /// An event on the wagon as the platform describes it.
    fn act(v: f64, t: f64, x: [f64; 2]) -> [f64; 2] {
        [x[0] + v * t, x[1]]
    }
}

impl Scene for Throw {
    fn frame(&self, t: f64) -> Frame {
        // Half speed, so that the eye can follow. Each throw starts where the last one ended, and the
        // platform sees the wagon return to the left after each.
        let s = (0.5 * t).rem_euclid(self.air());
        let [x, y, vx, vy] = self.ball(s);
        let reach = (self.wagon.max(1.0) + self.along.abs()) * self.air();
        let high = HAND + 0.5 * self.up * self.up / G + 0.5;
        let path = |v: f64, to: f64| {
            curve(0.0, to.max(1e-6), 60, |u| u)
                .iter()
                .map(|p| {
                    let b = self.ball(p[0]);
                    Self::act(v, p[0], [b[0], b[1]])
                })
                .collect::<Vec<_>>()
        };
        let scene = |v: f64, x0: f64, x1: f64| {
            let shift = v * s;
            let at = Self::act(v, s, [x, y]);
            let k = 0.14;
            vec![
                line(vec![[x0, 0.0], [x1, 0.0]], Ink::Faint, 2.0),
                // The wagon, and the hand that throws.
                line(vec![[shift - 1.2, 0.35], [shift + 1.2, 0.35]], Ink::Muted, 5.0),
                disc([shift - 0.8, 0.17], 6.0, Ink::Muted),
                disc([shift + 0.8, 0.17], 6.0, Ink::Muted),
                line(vec![[shift, 0.35], [shift, HAND - 0.08]], Ink::Muted, 3.0),
                dashed(path(v, self.air()), Ink::Faint, 1.5),
                line(path(v, s), Ink::Primary, 2.5),
                arrow(at, [at[0] + k * (vx + v), at[1] + k * vy], Ink::Secondary),
                disc(at, 8.0, Ink::Primary),
            ]
        };
        let wide = |from: f64, to: f64| [from - 1.5, -0.3, to + 1.5, high];
        let (near, far) = (self.along.min(0.0) * self.air(), self.along.max(0.0) * self.air());
        let platform = wide((self.along * self.air()).min(0.0), reach);
        let mut ground = scene(self.wagon, platform[0], platform[2]);
        for i in 0..=(reach as i32 + 1) {
            ground.push(line(vec![[f64::from(i), -0.12], [f64::from(i), 0.0]], Ink::Faint, 1.5));
        }
        Frame {
            t,
            panels: vec![
                stage("Seen on the wagon", wide(near, far), scene(0.0, near - 1.5, far + 1.5)),
                stage("Seen from the platform", platform, ground),
            ],
            readouts: vec![
                readout("Speed on the wagon", vx.hypot(vy), "m/s"),
                readout("Speed from the platform", (vx + self.wagon).hypot(vy), "m/s"),
                readout("Height, for both", y, "m"),
                readout("Time in the air, for both", self.air(), "s"),
                readout("Length of the throw outside", (self.wagon + self.along) * self.air(), "m"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn(f64, [f64; 4]) -> f64| curve(0.0, self.air(), 100, |s| f(s, self.ball(s)));
        vec![
            chart(
                "Distance along the track in one throw",
                "time after the throw (s)",
                "distance (m)",
                vec![
                    series("On the wagon", Ink::Primary, over(&|_, b| b[0])),
                    series("From the platform", Ink::Secondary, over(&|s, b| b[0] + self.wagon * s)),
                ],
            ),
            chart(
                "Height in one throw",
                "time after the throw (s)",
                "height (m)",
                vec![series("For both", Ink::Primary, over(&|_, b| b[1]))],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // The platform works alone: Newton's law from the speed that it sees at the throw.
        let start = [0.0, HAND, self.along + self.wagon, self.up];
        let run = rk4(start, self.air() / 200.0, self.air(), |_, s| [s[2], s[3], 0.0, -G]);
        let (mut shift, mut back): (f64, f64) = (0.0, 0.0);
        for (s, seen) in run.sampled(40) {
            let b = self.ball(s);
            let told = Self::act(self.wagon, s, [b[0], b[1]]);
            shift = shift.max((seen[0] - told[0]).hypot(seen[1] - told[1]));
            let home = Self::act(-self.wagon, s, [seen[0], seen[1]]);
            back = back.max((home[0] - b[0]).hypot(home[1] - b[1]));
        }
        vec![
            proved("The platform's own physics gives the shifted path", "GalileanGroup.actSpace_apply", shift, 1e-12),
            proved("The opposite velocity leads back to the wagon", "GalileanGroup.inv_velocity", back, 1e-12),
        ]
    }
}
