use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Point, Prim, SceneSpec};
use std::f64::consts::PI;

const NS: &str = "Electromagnetism.TempDistElectromagneticPotential.threeDimPointParticle";
const VIEW: [f64; 4] = [-3.0, -2.2, 3.0, 2.2];
/// Half the distance between the charges.
const HALF: f64 = 1.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "charges",
            title: "Two charges",
            domain: Domain::Electromagnetism,
            idea: "Count the field that leaves a closed surface and you know the charge inside, wherever it sits.",
            explore: &[
                "Watch the sphere cross a charge. The flux jumps, and between crossings it does not move.",
                "Make the charges equal and opposite. A sphere around both counts zero.",
                "Change the radius. The count changes only when a charge enters or leaves.",
            ],
            equation: r"\oint \mathbf E\cdot d\mathbf A = \frac{q_\text{inside}}{\varepsilon_0}",
            duration: 16.0,
        },
        vec![
            param("q1", "q₁", "Left charge", "", [-2.0, 2.0, 0.1], 1.0),
            param("q2", "q₂", "Right charge", "", [-2.0, 2.0, 0.1], -1.0),
            param("radius", "R", "Sphere radius", "", [0.3, 1.6, 0.05], 0.6),
        ],
        vec![
            defines(NS, "One point charge. The scene adds two of them, in units with ε₀ = 1."),
            defines(&format!("{NS}_electricField"), "The field falls with the square of the distance."),
            checks(&format!("{NS}_div_electricField"), "Field starts and ends only on charge."),
        ],
    )
}

struct Charges {
    q: [f64; 2],
    radius: f64,
    lines: Vec<Vec<Point>>,
    duration: f64,
}

impl Charges {
    /// `∇·E = q δ`, so each charge contributes `q / 4πr²`.
    fn field(&self, p: Point) -> Point {
        let mut e = [0.0; 2];
        for (q, x) in self.q.iter().zip([-HALF, HALF]) {
            let d = [p[0] - x, p[1]];
            let r3 = (d[0] * d[0] + d[1] * d[1]).powf(1.5).max(1e-9);
            e = [e[0] + q * d[0] / (4.0 * PI * r3), e[1] + q * d[1] / (4.0 * PI * r3)];
        }
        e
    }

    fn potential(&self, p: Point) -> f64 {
        let at = |q: f64, x: f64| q / (4.0 * PI * (p[0] - x).hypot(p[1]).max(1e-9));
        at(self.q[0], -HALF) + at(self.q[1], HALF)
    }

    /// Flux through a sphere centred on the axis, by the midpoint rule in
    /// `cos θ`. Symmetry around the axis makes one dimension enough.
    fn flux(&self, x: f64) -> f64 {
        let n = 4000;
        let r = self.radius;
        (0..n)
            .map(|i| {
                let c = -1.0 + 2.0 * (f64::from(i) + 0.5) / f64::from(n);
                let s = (1.0 - c * c).sqrt();
                let e = self.field([x + r * c, r * s]);
                (e[0] * c + e[1] * s) * 2.0 / f64::from(n)
            })
            .sum::<f64>()
            * 2.0
            * PI
            * r
            * r
    }

    fn enclosed(&self, x: f64) -> f64 {
        self.q.iter().zip([-HALF, HALF]).filter(|(_, c)| (x - c).abs() < self.radius).map(|(q, _)| q).sum()
    }

    fn sphere(&self, t: f64) -> f64 {
        -2.2 * (2.0 * PI * t / self.duration).cos()
    }

    /// Distance from the sphere to the nearest charge, where the sum is hard.
    fn clearance(&self, x: f64) -> f64 {
        [-HALF, HALF].iter().map(|c| ((x - c).abs() - self.radius).abs()).fold(f64::INFINITY, f64::min)
    }
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    let mut s = Charges { q: [p["q1"], p["q2"]], radius: p["radius"], lines: vec![], duration };
    for (q, x) in s.q.into_iter().zip([-HALF, HALF]) {
        if q.abs() < 0.05 {
            continue;
        }
        let n = (8.0 * q.abs()).round().max(4.0) as usize;
        for k in 0..n {
            let a = 2.0 * PI * (k as f64 + 0.5) / n as f64;
            let mut at = [x + 0.08 * a.cos(), 0.08 * a.sin()];
            let mut line = vec![at];
            for _ in 0..700 {
                // Unit steps along the field, by the midpoint rule.
                let step = |p: Point, h: f64| {
                    let e = s.field(p);
                    let m = e[0].hypot(e[1]).max(1e-12);
                    [p[0] + h * q.signum() * e[0] / m, p[1] + h * q.signum() * e[1] / m]
                };
                let mid = step(at, 0.01);
                let far = step(mid, 0.02);
                at = [at[0] + far[0] - mid[0], at[1] + far[1] - mid[1]];
                line.push(at);
                let hit = [-HALF, HALF].iter().any(|c| (at[0] - c).hypot(at[1]) < 0.06);
                if hit || at[0].abs() > 5.0 || at[1].abs() > 2.6 {
                    break;
                }
            }
            s.lines.push(line.into_iter().step_by(3).collect());
        }
    }
    Box::new(s)
}

impl Scene for Charges {
    fn frame(&self, t: f64) -> Frame {
        let x = self.sphere(t);
        let inside = self.enclosed(x);
        let mut prims = vec![field([-5.0, -2.2, 5.0, 2.2], 64, [Ink::Primary, Ink::Secondary], |p| {
            (3.0 * self.potential(p)).tanh()
        })];
        prims.extend(self.lines.iter().map(|l| line(l.clone(), Ink::Muted, 1.0)));
        for (q, c) in self.q.iter().zip([-HALF, HALF]) {
            let ink = if *q >= 0.0 { Ink::Primary } else { Ink::Secondary };
            prims.push(disc([c, 0.0], 6.0 + 4.0 * q.abs(), ink));
        }
        let ring = circle([x, 0.0], self.radius);
        prims.push(Prim::Area { pts: ring.clone(), ink: Ink::Tertiary, alpha: 0.14 });
        prims.push(line(ring, Ink::Tertiary, 2.5));
        for k in 0..12 {
            let a = 2.0 * PI * f64::from(k) / 12.0;
            let n = [a.cos(), a.sin()];
            let from = [x + self.radius * n[0], self.radius * n[1]];
            let e = self.field(from);
            let out = (e[0] * n[0] + e[1] * n[1]) * 4.0;
            let len = out.signum() * out.abs().min(0.5);
            prims.push(arrow(from, [from[0] + len * n[0], from[1] + len * n[1]], Ink::Tertiary));
        }
        Frame {
            t,
            panels: vec![stage("Potential, field lines and a closed sphere", VIEW, prims)],
            readouts: vec![
                readout("Flux through the sphere", self.flux(x), ""),
                readout("Charge inside", inside, ""),
                readout("Sphere centre", x, ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pts = (0..=240)
            .map(|i| {
                let t = self.duration * f64::from(i) / 240.0;
                [t, self.flux(self.sphere(t))]
            })
            .collect();
        vec![timeline("Flux through the sphere", "flux", vec![series("Flux", Ink::Tertiary, pts)])]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let centres = (0..=60).map(|i| -2.2 + 4.4 * f64::from(i) / 60.0).filter(|x| self.clearance(*x) > 0.08);
        let gauss = centres.map(|x| (self.flux(x) - self.enclosed(x)).abs()).fold(0.0, f64::max);
        let h = 1e-5;
        let slope = [[0.3, 0.7], [-1.9, 0.4], [2.1, -1.0], [0.0, 1.5]]
            .map(|[x, y]| {
                let e = self.field([x, y]);
                let dx = (self.potential([x + h, y]) - self.potential([x - h, y])) / (2.0 * h);
                let dy = (self.potential([x, y + h]) - self.potential([x, y - h])) / (2.0 * h);
                (e[0] + dx).abs().max((e[1] + dy).abs())
            })
            .into_iter()
            .fold(0.0, f64::max);
        vec![
            proved("Flux equals the charge inside", &format!("{NS}_div_electricField"), gauss, 2e-3),
            standard("The field is the slope of the potential", slope, 1e-7),
        ]
    }
}
