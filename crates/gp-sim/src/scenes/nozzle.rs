use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::PI;

const NS: &str = "FluidDynamics";
const HALF: f64 = 3.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "narrow-pipe",
            title: "Water in a narrow pipe",
            domain: Domain::Mechanics,
            idea: "Where the pipe is narrow the water runs faster, and its pressure is lower, not higher.",
            explore: &[
                "Follow the line of dots. It stretches out in the narrow part, because the front is already faster.",
                "Make the throat narrower. The pressure there falls much faster than the speed rises.",
                "Open the throat fully. Speed and pressure are the same everywhere.",
            ],
            equation: r"\tfrac12 u^2 + \frac{p}{\rho} = \text{constant}",
            duration: 12.0,
        },
        vec![
            param("throat", "d", "Width of the throat", "", [0.3, 1.0, 0.05], 0.5),
            param("speed", "u₀", "Speed at the entry", "m/s", [0.3, 1.5, 0.1], 0.8),
        ],
        vec![
            defines(&format!("{NS}.bernoulliFunction"), "u²/2 plus enthalpy, here p/ρ, plus height."),
            defines(&format!("{NS}.BernoulliLaw"), "The statement that this function is the same everywhere."),
            defines(&format!("{NS}.CauchyFlow.ConvectiveCauchyMomentumEquation"), "Newton's law for a moving fluid."),
        ],
    )
}

struct Pipe {
    throat: f64,
    speed: f64,
    /// Travel time from the entry to each of evenly spaced places.
    clock: Vec<f64>,
}

const N: usize = 1200;

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let mut pipe = Pipe { throat: p["throat"], speed: p["speed"], clock: vec![0.0] };
    let h = 2.0 * HALF / N as f64;
    for i in 0..N {
        let mid = -HALF + (i as f64 + 0.5) * h;
        pipe.clock.push(pipe.clock[i] + h / pipe.u(mid));
    }
    Box::new(pipe)
}

impl Pipe {
    /// Width of the pipe, 1 at both ends.
    fn width(&self, x: f64) -> f64 {
        if x.abs() > 2.0 { 1.0 } else { 1.0 - (1.0 - self.throat) * 0.5 * (1.0 + (PI * x / 2.0).cos()) }
    }
    fn u(&self, x: f64) -> f64 {
        self.speed / self.width(x)
    }
    /// Pressure above that of the entry, for water, in kPa. 1 m²/s² of u² is 1 kPa.
    fn pressure(&self, x: f64) -> f64 {
        0.5 * (self.speed.powi(2) - self.u(x).powi(2))
    }
    /// Where water is that entered `t` ago.
    fn place(&self, t: f64) -> f64 {
        let i = self.clock.partition_point(|c| *c <= t).clamp(1, N);
        let f = (t - self.clock[i - 1]) / (self.clock[i] - self.clock[i - 1]);
        -HALF + 2.0 * HALF * (i as f64 - 1.0 + f) / N as f64
    }
}

impl Scene for Pipe {
    fn frame(&self, t: f64) -> Frame {
        let wall = |s: f64| curve(-HALF, HALF, 120, |x| 0.5 * s * self.width(x));
        let mut shape = wall(1.0);
        shape.extend(wall(-1.0).into_iter().rev());
        let mut prims = vec![
            gp_scene::Prim::Area { pts: shape, ink: Ink::Primary, alpha: 0.1 },
            line(wall(1.0), Ink::Muted, 3.0),
            line(wall(-1.0), Ink::Muted, 3.0),
        ];
        let total = self.clock[N];
        // Water enters in equal amounts of time, so columns spread where it is fast.
        let (mut dots, mut line_) = (vec![], vec![]);
        let gap = total / 26.0;
        for i in 0..26 {
            let x = self.place((t + f64::from(i) * gap).rem_euclid(total));
            for k in -4..=4 {
                dots.push([x, 0.1 * f64::from(k) * self.width(x)]);
            }
        }
        for k in -8..=8 {
            let x = self.place(t.rem_euclid(total));
            line_.push([x, 0.055 * f64::from(k) * self.width(x)]);
        }
        prims.push(gp_scene::Prim::Dots { pts: dots, r: 2.5, ink: Ink::Primary });
        prims.push(gp_scene::Prim::Dots { pts: line_, r: 3.0, ink: Ink::Warm });
        // Open tubes on top: the water stands as high as the pressure lifts it.
        let least = self.pressure(0.0).min(-1e-9);
        for x in [-2.5, -1.0, 0.0, 1.0, 2.5] {
            let (foot, w) = (0.5 * self.width(x), 0.07);
            let high = 1.5 - (1.5 - 0.62) * (self.pressure(x) / least) * (1.0 - self.throat) / 0.7;
            prims.push(gp_scene::Prim::Area {
                pts: vec![[x - w, foot], [x + w, foot], [x + w, high], [x - w, high]],
                ink: Ink::Primary,
                alpha: 0.5,
            });
            for s in [-w, w] {
                prims.push(line(vec![[x + s, foot], [x + s, 1.75]], Ink::Muted, 1.5));
            }
        }
        Frame {
            t,
            panels: vec![stage("Tubes show the pressure, not to scale", [-HALF, -0.8, HALF, 1.9], prims)],
            readouts: vec![
                readout("Speed in the throat", self.u(0.0), "m/s"),
                readout("Pressure drop", -self.pressure(0.0), "kPa"),
                readout("Flow for each metre of depth", self.speed, "m²/s"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        vec![
            chart(
                "Speed along the pipe",
                "position",
                "speed (m/s)",
                vec![series("Water", Ink::Primary, curve(-HALF, HALF, 160, |x| self.u(x)))],
            ),
            chart(
                "Pressure along the pipe",
                "position",
                "pressure above the entry (kPa)",
                vec![series("Water", Ink::Secondary, curve(-HALF, HALF, 160, |x| self.pressure(x)))],
            ),
        ]
    }

    fn checks(&self) -> Vec<LawCheck> {
        // Push a drop through the pipe with Newton's law: the gain of speed comes from the pressure slope alone.
        let h = 1e-5;
        let newton = (-39..40)
            .map(|i| 0.05 * f64::from(i) + 0.013)
            .map(|x| {
                let slope = (self.pressure(x + h) - self.pressure(x - h)) / (2.0 * h);
                let gain = self.u(x) * (self.u(x + h) - self.u(x - h)) / (2.0 * h);
                (gain + slope).abs() / self.u(0.0).powi(2)
            })
            .fold(0.0, f64::max);
        let flow = (0..=60)
            .map(|i| -HALF + 0.1 * f64::from(i))
            .map(|x| (self.u(x) * self.width(x) / self.speed - 1.0).abs())
            .fold(0.0, f64::max);
        let drop = (self.place(0.4 * self.clock[N]), self.place(0.4 * self.clock[N] + 1e-4));
        let moving = ((drop.1 - drop.0) / 1e-4 / self.u(drop.0) - 1.0).abs();
        vec![
            standard("Newton's law holds along the pipe", newton, 1e-8),
            standard("The same water passes everywhere", flow, 1e-13),
            standard("The dots move at the speed of the water", moving, 2e-2),
        ]
    }
}
