use crate::integrate::{Track, rk4};
use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, Prim, SceneSpec};

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "tennis-racket",
            title: "The tennis racket effect",
            domain: Domain::Mechanics,
            idea: "A body spins steadily around its longest and shortest axes, and tumbles around the one between.",
            explore: &[
                "Spin it around the middle axis. It looks steady, then flips, again and again.",
                "Change to the long or the short axis. The flips stop.",
                "Make the first nudge smaller. The flip comes later. It still comes.",
            ],
            equation: r"I\dot{\boldsymbol\omega} = (I\boldsymbol\omega)\times\boldsymbol\omega",
            duration: 24.0,
        },
        vec![
            choice("axis", "Spin around", &["Middle axis", "Long axis", "Short axis"]),
            param("spin", "ω", "Spin", "rad/s", [1.0, 5.0, 0.1], 3.0),
            param("nudge", "ε", "First nudge", "%", [0.1, 10.0, 0.1], 1.0),
        ],
        vec![
            defines("RigidBody.inertiaTensor", "How hard the body is to turn around each axis."),
            defines("RigidBody.angularMomentum", "The inertia tensor applied to the spin."),
            checks(
                "RigidBody.rotationalKineticEnergy_eq_angularMomentum",
                "The energy is half the spin times the angular momentum.",
            ),
        ],
    )
}

/// Half the edges of the box along the body axes, long to short.
const EDGE: [f64; 3] = [1.0, 0.55, 0.14];

struct Body {
    inertia: [f64; 3],
    /// Spin in the body frame, then the orientation as a unit quaternion.
    track: Track<7>,
}

fn rotate([w, x, y, z]: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let t = [2.0 * (y * v[2] - z * v[1]), 2.0 * (z * v[0] - x * v[2]), 2.0 * (x * v[1] - y * v[0])];
    [
        v[0] + w * t[0] + y * t[2] - z * t[1],
        v[1] + w * t[1] + z * t[0] - x * t[2],
        v[2] + w * t[2] + x * t[1] - y * t[0],
    ]
}

fn turn(s: &[f64; 7]) -> [f64; 4] {
    let q = [s[3], s[4], s[5], s[6]];
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    q.map(|v| v / n)
}

impl Body {
    fn momentum(&self, s: &[f64; 7]) -> [f64; 3] {
        std::array::from_fn(|i| self.inertia[i] * s[i])
    }
    fn energy(&self, s: &[f64; 7]) -> f64 {
        0.5 * (0..3).map(|i| s[i] * self.momentum(s)[i]).sum::<f64>()
    }
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    // A uniform box of mass 3, so the factors of a third drop out.
    let sq = EDGE.map(|e| e * e);
    let inertia = [sq[1] + sq[2], sq[0] + sq[2], sq[0] + sq[1]];
    let axis = [1, 0, 2][p["axis"].round() as usize % 3];
    let (spin, nudge) = (p["spin"], p["nudge"] / 100.0);
    let mut start = [nudge * spin, nudge * spin, nudge * spin, 1.0, 0.0, 0.0, 0.0];
    start[axis] = spin;
    // Stand the chosen axis up, so that the spin is seen from the side.
    let h = 0.5f64.sqrt();
    let stand = [[h, 0.0, -h, 0.0], [h, h, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]][axis];
    start[3..].copy_from_slice(&stand);
    let track = rk4(start, 0.002, duration, |_, s| {
        let [a, b, c, w, x, y, z] = *s;
        let i = inertia;
        [
            (i[1] - i[2]) * b * c / i[0],
            (i[2] - i[0]) * c * a / i[1],
            (i[0] - i[1]) * a * b / i[2],
            0.5 * (-x * a - y * b - z * c),
            0.5 * (w * a + y * c - z * b),
            0.5 * (w * b + z * a - x * c),
            0.5 * (w * c + x * b - y * a),
        ]
    });
    Box::new(Body { inertia, track })
}

impl Scene for Body {
    fn frame(&self, t: f64) -> Frame {
        let s = self.track.at(t);
        let q = turn(&s);
        let (yaw, tilt) = (0.5, 0.35);
        let flat = |v: [f64; 3]| project(v, yaw, tilt);
        let corner = |k: usize| std::array::from_fn(|i| if k >> i & 1 == 1 { EDGE[i] } else { -EDGE[i] });
        // Distance towards the camera orders the faces, far ones first.
        let depth = |v: [f64; 3]| {
            let (sy, cy) = f64::sin_cos(yaw);
            let y = sy * v[0] + cy * v[1];
            y * tilt.cos() - v[2] * tilt.sin()
        };
        let mut faces = vec![];
        for axis in 0..3 {
            for side in [0usize, 1] {
                let (u, v) = (1 << ((axis + 1) % 3), 1 << ((axis + 2) % 3));
                let base = side << axis;
                let pts: Vec<[f64; 3]> =
                    [base, base | u, base | u | v, base | v].map(|k| rotate(q, corner(k))).to_vec();
                let far = pts.iter().map(|p| depth(*p)).sum::<f64>();
                let ink = match (axis, side) {
                    (2, 1) => Ink::Primary,
                    (2, _) => Ink::Secondary,
                    _ => Ink::Muted,
                };
                faces.push((far, pts.iter().map(|p| flat(*p)).collect::<Vec<_>>(), ink));
            }
        }
        faces.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut prims = vec![];
        for (_, mut pts, ink) in faces.into_iter().skip(3) {
            prims.push(Prim::Area { pts: pts.clone(), ink, alpha: 0.8 });
            pts.push(pts[0]);
            prims.push(line(pts, Ink::Text, 1.2));
        }
        let m = rotate(q, self.momentum(&s));
        let len = m.iter().map(|v| v * v).sum::<f64>().sqrt();
        prims.push(arrow([0.0; 2], flat(m.map(|v| 1.5 * v / len)), Ink::Tertiary));
        prims.push(label(flat(m.map(|v| 1.68 * v / len)), "L", Ink::Tertiary));
        let w = rotate(q, [s[0], s[1], s[2]]);
        let speed = w.iter().map(|v| v * v).sum::<f64>().sqrt();
        prims.push(arrow([0.0; 2], flat(w.map(|v| 1.25 * v / speed)), Ink::Warm));
        prims.push(label(flat(w.map(|v| 1.42 * v / speed)), "ω", Ink::Warm));
        Frame {
            t,
            panels: vec![stage("One box, no forces", [-1.9, -1.7, 1.9, 1.9], prims)],
            readouts: vec![
                readout("Energy", self.energy(&s), "J"),
                readout("Angular momentum", len, "kg m²/s"),
                readout("Spin, long axis", s[0], "rad/s"),
                readout("Spin, middle axis", s[1], "rad/s"),
                readout("Spin, short axis", s[2], "rad/s"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let pts = |k: usize| self.track.sampled(500).map(|(t, s)| [t, s[k]]).collect();
        vec![timeline(
            "Spin around each axis of the body",
            "rad/s",
            vec![
                series("Long", Ink::Primary, pts(0)),
                series("Middle", Ink::Warm, pts(1)),
                series("Short", Ink::Tertiary, pts(2)),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let space = |s: &[f64; 7]| rotate(turn(s), self.momentum(s));
        let first = space(&self.track.states[0]);
        let size = first.iter().map(|v| v * v).sum::<f64>().sqrt();
        let wander = self
            .track
            .states
            .iter()
            .map(|s| space(s).iter().zip(first).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / size)
            .fold(0.0, f64::max);
        let halves = self
            .track
            .states
            .iter()
            .step_by(50)
            .map(|s| {
                // Kinetic energy of the turning mass, summed over the box.
                let n = 2;
                let g = 1.0 / 3f64.sqrt();
                let mut sum = 0.0;
                for k in 0..n * n * n {
                    let r: [f64; 3] = std::array::from_fn(|i| if k >> i & 1 == 1 { g * EDGE[i] } else { -g * EDGE[i] });
                    let v = [s[1] * r[2] - s[2] * r[1], s[2] * r[0] - s[0] * r[2], s[0] * r[1] - s[1] * r[0]];
                    sum += 0.5 * (3.0 / 8.0) * v.iter().map(|v| v * v).sum::<f64>();
                }
                (sum - self.energy(s)).abs() / sum
            })
            .fold(0.0, f64::max);
        vec![
            proved(
                "Energy is half of spin times momentum",
                "RigidBody.rotationalKineticEnergy_eq_angularMomentum",
                halves,
                1e-12,
            ),
            standard("Energy is conserved", self.track.drift(|s| self.energy(s)), 1e-8),
            standard("Angular momentum keeps its size and direction", wander, 1e-6),
        ]
    }
}
