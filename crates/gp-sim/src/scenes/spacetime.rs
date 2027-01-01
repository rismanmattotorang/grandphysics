use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Point, SceneSpec};
use std::f64::consts::PI;

const NS: &str = "LinearFrameTransformation";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "spacetime",
            title: "Spacetime diagram",
            domain: Domain::Relativity,
            idea: "Moving observers disagree about when and where, and agree about the interval.",
            explore: &[
                "The two green flashes happen together at rest. Watch one of them come first for the moving observer.",
                "Follow an event. It slides along a hyperbola and never crosses the light.",
                "Raise the speed towards 1. The axes close on the light ray and never reach it.",
            ],
            equation: r"s^2 = t^2 - x^2",
            duration: 12.0,
        },
        vec![
            param("beta", "β", "Top speed", "c", [-0.95, 0.95, 0.05], 0.6),
            param("te", "t", "Event time", "", [-3.0, 3.0, 0.1], 2.0),
            param("xe", "x", "Event place", "", [-3.0, 3.0, 0.1], 0.8),
        ],
        vec![
            defines("LorentzGroup.boost", "The change to a moving observer's coordinates."),
            defines(&format!("{NS}.interval"), "Time squared minus distance squared, with K = 1/c²."),
            checks(&format!("{NS}.PreservesInterval.mul_sub_inner"), "Such a change keeps the interval of every pair."),
        ],
    )
}

struct Diagram {
    beta: f64,
    event: Point,
    duration: f64,
}

/// `[x, t]` seen by an observer with speed `b`.
fn boost(b: f64, [x, t]: Point) -> Point {
    let g = 1.0 / (1.0 - b * b).sqrt();
    [g * (x - b * t), g * (t - b * x)]
}

fn interval([x, t]: Point) -> f64 {
    t * t - x * x
}

impl Diagram {
    fn speed(&self, t: f64) -> f64 {
        self.beta * 0.5 * (1.0 - (2.0 * PI * t / self.duration).cos())
    }
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    Box::new(Diagram { beta: p["beta"], event: [p["xe"], p["te"]], duration })
}

impl Scene for Diagram {
    fn frame(&self, t: f64) -> Frame {
        let b = self.speed(t);
        let mut prims = vec![];
        for k in -8..=8 {
            let k = f64::from(k);
            prims.push(line(vec![boost(b, [k, -14.0]), boost(b, [k, 14.0])], Ink::Faint, 1.0));
            prims.push(line(vec![boost(b, [-14.0, k]), boost(b, [14.0, k])], Ink::Faint, 1.0));
        }
        prims.push(area(vec![[-5.0, 5.0], [0.0, 0.0], [5.0, 5.0]], 5.0, Ink::Secondary, 0.08));
        for s in [-1.0, 1.0] {
            prims.push(line(vec![[-5.0, -5.0 * s], [5.0, 5.0 * s]], Ink::Secondary, 2.0));
        }
        prims.push(line(vec![boost(b, [0.0, -14.0]), boost(b, [0.0, 14.0])], Ink::Muted, 1.8));
        prims.push(line(vec![boost(b, [-14.0, 0.0]), boost(b, [14.0, 0.0])], Ink::Muted, 1.8));
        let path: Vec<Point> = (0..=100).map(|i| boost(-0.985 + 1.97 * f64::from(i) / 100.0, self.event)).collect();
        prims.push(dashed(path, Ink::Warm, 1.6));
        // Two flashes that are simultaneous at rest.
        let flash = [[-1.5, 1.0], [1.5, 1.0]].map(|e| boost(b, e));
        prims.push(line(flash.to_vec(), Ink::Tertiary, 1.5));
        prims.extend(flash.map(|e| disc(e, 6.0, Ink::Tertiary)));
        let e = boost(b, self.event);
        prims.push(disc(e, 9.0, Ink::Warm));
        prims.push(label([3.35, 3.05], "light", Ink::Secondary));
        Frame {
            t,
            panels: vec![
                graph("What the moving observer draws", [-4.0, -4.0, 4.0, 4.0], ["place", "time"], prims).square(),
            ],
            readouts: vec![
                readout("Observer's speed", b, "c"),
                readout("Event time", e[1], ""),
                readout("Event place", e[0], ""),
                readout("Interval squared", interval(e), ""),
                readout("Gap between the flashes", flash[1][1] - flash[0][1], ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pts = |f: &dyn Fn(Point) -> f64| {
            (0..=200)
                .map(|i| self.duration * f64::from(i) / 200.0)
                .map(|t| [t, f(boost(self.speed(t), self.event))])
                .collect()
        };
        vec![timeline(
            "The event for each observer",
            "value",
            vec![
                series("Time", Ink::Primary, pts(&|e| e[1])),
                series("Place", Ink::Secondary, pts(&|e| e[0])),
                series("Interval squared", Ink::Warm, pts(&interval)),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let s0 = interval(self.event);
        let (mut drift, mut light) = (0.0f64, 0.0f64);
        for i in 0..=500 {
            let b = self.speed(self.duration * f64::from(i) / 500.0);
            drift = drift.max((interval(boost(b, self.event)) - s0).abs());
            light = light.max(interval(boost(b, [2.0, 2.0])).abs());
        }
        vec![
            proved(
                "The interval is the same for everyone",
                &format!("{NS}.PreservesInterval.mul_sub_inner"),
                drift,
                1e-11,
            ),
            standard("Light keeps its speed", light, 1e-11),
        ]
    }
}
