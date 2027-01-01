use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const LAST: f64 = 10.0;
/// The drive in metres, seconds and kilograms.
const ROAD: f64 = 60.0;
const MASS: f64 = 1000.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "change-of-units",
            title: "New units, same car",
            domain: Domain::Mechanics,
            idea: "Change the units and every number changes. A true law does not notice.",
            explore: &[
                "Make the unit of length longer. The numbers for road, speed and energy all shrink, and the car drives as before.",
                "Look at the two ratios. The right formula stays at 1, and the wrong one moves with the units.",
                "Double the unit of time. The speed doubles, and the energy becomes four times as large.",
            ],
            equation: r"E = \tfrac12 m v^2 \qquad [E] = M L^2 T^{-2}",
            duration: LAST,
        },
        vec![
            param("length", "L", "Unit of length", "m", [0.25, 5.0, 0.05], 1.0),
            param("time", "T", "Unit of time", "s", [0.5, 5.0, 0.1], 1.0),
            param("mass", "M", "Unit of mass", "kg", [100.0, 2000.0, 100.0], 1000.0),
        ],
        vec![
            defines("LTMCTUnitChoices.dimScale", "The factor for a quantity of any dimension."),
            checks("LTMCTUnitChoices.dimScale_apply", "Each unit enters with the power of its dimension."),
            checks("LTMCTUnitChoices.dimScale_transitive", "A detour over other units changes nothing."),
            checks("UnitExamples.speedEq_isDimensionallyCorrect", "Speed is distance over time in all units."),
            checks(
                "UnitExamples.energyMassWithDimNot_not_isDimensionallyCorrect",
                "A formula with a wrong power fails in some units.",
            ),
        ],
    )
}

/// Units of length, time and mass, each in SI.
type Units = [f64; 3];

/// The number for 1 of the units `from` in the units `to`, for the dimension L^l · T^t · M^m.
fn scale(from: Units, to: Units, [l, t, m]: [i32; 3]) -> f64 {
    (from[0] / to[0]).powi(l) * (from[1] / to[1]).powi(t) * (from[2] / to[2]).powi(m)
}

const SI: Units = [1.0; 3];
const LENGTH: [i32; 3] = [1, 0, 0];
const TIME: [i32; 3] = [0, 1, 0];
const WEIGHT: [i32; 3] = [0, 0, 1];
const SPEED: [i32; 3] = [1, -1, 0];
const ENERGY: [i32; 3] = [2, -2, 1];

struct Drive {
    units: Units,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Drive { units: [p["length"], p["time"], p["mass"]] })
}

/// The energy as a number in `to`, divided by what the right and a wrong formula give there.
fn ratios(to: Units) -> [f64; 2] {
    let v = ROAD / LAST;
    let energy = 0.5 * MASS * v * v * scale(SI, to, ENERGY);
    let (m, v) = (MASS * scale(SI, to, WEIGHT), v * scale(SI, to, SPEED));
    // The wrong formula is off by a constant as well, so that it happens to be right in SI.
    [energy / (0.5 * m * v * v), energy / (0.5 * (ROAD / LAST) * m * v)]
}

impl Scene for Drive {
    fn frame(&self, t: f64) -> Frame {
        let [l, tick, _] = self.units;
        let x = ROAD * t / LAST;
        let mut prims = vec![
            line(vec![[0.0, 0.0], [ROAD, 0.0]], Ink::Muted, 2.0),
            // The car.
            gp_scene::Prim::Area {
                pts: vec![
                    [x - 5.0, 1.0],
                    [x, 1.0],
                    [x, 2.6],
                    [x - 1.2, 2.6],
                    [x - 2.0, 4.0],
                    [x - 4.0, 4.0],
                    [x - 5.0, 2.6],
                ],
                ink: Ink::Primary,
                alpha: 0.8,
            },
            disc([x - 4.0, 0.9], 5.0, Ink::Text),
            disc([x - 1.0, 0.9], 5.0, Ink::Text),
        ];
        // One mark for each unit of length, a longer one with a number for each ten.
        let marks = (ROAD / l) as usize;
        let every = if marks > 120 { 20 } else { 10 };
        for i in 0..=marks {
            let at = i as f64 * l;
            let long = i % every == 0;
            prims.push(line(
                vec![[at, 0.0], [at, if long { -2.0 } else { -1.0 }]],
                if at <= x { Ink::Primary } else { Ink::Faint },
                1.5,
            ));
            if long {
                prims.push(label([at, -3.8], format!("{i}"), Ink::Text));
            }
        }
        // The clock turns once in ten units of time.
        let (cx, cy, r) = (ROAD - 8.0, 13.0, 5.0);
        prims.push(line(circle([cx, cy], r), Ink::Muted, 1.5));
        for i in 0..10 {
            let (s, c) = (36.0 * f64::from(i)).to_radians().sin_cos();
            prims.push(line(vec![[cx + 0.82 * r * s, cy + 0.82 * r * c], [cx + r * s, cy + r * c]], Ink::Muted, 1.5));
        }
        let (s, c) = (36.0 * t / tick).to_radians().sin_cos();
        prims.push(line(vec![[cx, cy], [cx + 0.85 * r * s, cy + 0.85 * r * c]], Ink::Secondary, 3.0));
        let to = |v: f64, d: [i32; 3]| v * scale(SI, self.units, d);
        let v = ROAD / LAST;
        prims.push(label([14.0, 14.0], format!("road so far: {:.1}", to(x, LENGTH)), Ink::Text));
        prims.push(label([14.0, 10.5], format!("clock: {:.1}", to(t, TIME)), Ink::Text));
        let [right, wrong] = ratios(self.units);
        Frame {
            t,
            panels: vec![stage("The marks are your units", [-3.0, -6.0, ROAD + 3.0, 20.0], prims)],
            readouts: vec![
                readout("Mass", to(MASS, WEIGHT), "M"),
                readout("Speed", to(v, SPEED), "L/T"),
                readout("Energy", to(0.5 * MASS * v * v, ENERGY), "M·L²/T²"),
                readout("Energy / ½mv²", right, ""),
                readout("Energy / 3mv", wrong, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |k: usize| curve(0.25, 5.0, 95, |l| ratios([l, self.units[1], self.units[2]])[k]);
        vec![chart(
            "Energy divided by two formulas",
            "unit of length (m)",
            "ratio",
            vec![
                series("½mv², the right one", Ink::Primary, over(0)),
                series("3mv, right only in SI", Ink::Warm, over(1)),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let u = self.units;
        // A detour over feet, minutes and pounds.
        let detour: Units = [0.3048, 60.0, 0.453_592_37];
        let all = [LENGTH, TIME, WEIGHT, SPEED, ENERGY];
        let lost = all
            .iter()
            .map(|d| (scale(SI, detour, *d) * scale(detour, u, *d) / scale(SI, u, *d) - 1.0).abs())
            .fold(0.0, f64::max);
        let speed = ROAD * scale(SI, u, LENGTH) / (LAST * scale(SI, u, TIME));
        let told = ROAD / LAST * scale(SI, u, SPEED);
        vec![
            proved(
                "A detour over feet, minutes and pounds changes nothing",
                "LTMCTUnitChoices.dimScale_transitive",
                lost,
                1e-14,
            ),
            proved(
                "Speed is distance over time in your units",
                "UnitExamples.speedEq_isDimensionallyCorrect",
                (speed / told - 1.0).abs(),
                1e-14,
            ),
            standard("½mv² gives the energy in your units", (ratios(u)[0] - 1.0).abs(), 1e-14),
        ]
    }
}
