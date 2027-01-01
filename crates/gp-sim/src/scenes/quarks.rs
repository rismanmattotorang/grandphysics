use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "quark-mixing",
            title: "The quark triangle",
            domain: Domain::Particles,
            idea: "Three arrows that always close to a triangle. If the triangle has an area, matter and antimatter differ.",
            explore: &[
                "Set the phase to zero. The triangle falls flat, and so does the difference between matter and antimatter.",
                "Change any angle. The triangle changes its shape and still closes.",
                "The start values are close to the measured ones. See how small the area really is.",
            ],
            equation: r"V_{ud}V_{td}^* + V_{us}V_{ts}^* + V_{ub}V_{tb}^* = 0",
            duration: 8.0,
        },
        vec![
            param("t12", "θ₁₂", "Mixing of families 1 and 2", "°", [1.0, 45.0, 0.1], 13.0),
            param("t13", "θ₁₃", "Mixing of families 1 and 3", "°", [0.1, 20.0, 0.1], 0.2),
            param("t23", "θ₂₃", "Mixing of families 2 and 3", "°", [0.5, 45.0, 0.1], 2.4),
            param("delta", "δ", "Phase", "°", [0.0, 180.0, 1.0], 66.0),
        ],
        vec![
            defines("standParamAsMatrix", "The mixing matrix from three angles and one phase."),
            checks("standParamAsMatrix_unitary", "The matrix keeps the total probability."),
            checks("CKMMatrix.tRow_uRow_orthog", "The three arrows add up to zero."),
            defines("Invariant.jarlskogℂCKM", "Its imaginary part measures the difference of matter and antimatter."),
        ],
    )
}

type C = [f64; 2];

fn mul(a: C, b: C) -> C {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}
fn add(a: C, b: C) -> C {
    [a[0] + b[0], a[1] + b[1]]
}
fn conj(a: C) -> C {
    [a[0], -a[1]]
}

struct Mixing {
    /// Rows u, c, t and columns d, s, b.
    v: [[C; 3]; 3],
    sides: [C; 3],
    j: f64,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let ((s12, c12), (s13, c13), (s23, c23)) =
        (p["t12"].to_radians().sin_cos(), p["t13"].to_radians().sin_cos(), p["t23"].to_radians().sin_cos());
    let (sd, cd) = p["delta"].to_radians().sin_cos();
    // a + b·e^(iδ)
    let z = |a: f64, b: f64| [a + b * cd, b * sd];
    let v = [
        [[c12 * c13, 0.0], [s12 * c13, 0.0], [s13 * cd, -s13 * sd]],
        [z(-s12 * c23, -c12 * s13 * s23), z(c12 * c23, -s12 * s13 * s23), [s23 * c13, 0.0]],
        [z(s12 * s23, -c12 * s13 * c23), z(-c12 * s23, -s12 * s13 * c23), [c23 * c13, 0.0]],
    ];
    let sides = std::array::from_fn(|k| mul(v[0][k], conj(v[2][k])));
    let j = mul(mul(v[0][1], v[1][2]), mul(conj(v[0][2]), conj(v[1][1])))[1];
    Box::new(Mixing { v, sides, j })
}

impl Scene for Mixing {
    fn frame(&self, t: f64) -> Frame {
        let (inks, names) = ([Ink::Primary, Ink::Secondary, Ink::Warm], ["down", "strange", "bottom"]);
        // Turn the picture so that the strange side lies flat, and let the longest side fill it.
        let size = |z: C| z[0].hypot(z[1]);
        let long = self.sides.iter().map(|s| size(*s)).fold(0.0, f64::max);
        let base = self.sides[1];
        let turn = [base[0] / size(base) / long, base[1] / size(base) / long];
        let side = |k: usize| conj(mul(self.sides[k], conj(turn)));
        let order = [1, 0, 2];
        let mut corners = vec![[0.0, 0.0]];
        for k in order {
            corners.push(add(corners[corners.len() - 1], side(k)));
        }
        let middle = [0, 1].map(|i| corners[..3].iter().map(|c| c[i]).sum::<f64>() / 3.0);
        for c in &mut corners {
            *c = [2.0 * (c[0] - middle[0]), 2.0 * (c[1] - middle[1])];
        }
        let mut prims = vec![];
        if t >= 3.0 {
            prims.push(gp_scene::Prim::Area { pts: corners.clone(), ink: Ink::Tertiary, alpha: 0.2 });
        }
        for (n, k) in order.into_iter().enumerate() {
            let grown = (t - n as f64).clamp(0.0, 1.0);
            let (a, b) = (corners[n], corners[n + 1]);
            if grown > 0.0 {
                prims.push(arrow(a, [a[0] + grown * (b[0] - a[0]), a[1] + grown * (b[1] - a[1])], inks[k]));
                // Names stand outside the triangle.
                let m = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
                let out = m[0].hypot(m[1]).max(1e-9);
                let push = 1.0 + 0.22 / out;
                prims.push(label([push * m[0], push * m[1]], names[k], Ink::Text));
            }
        }
        prims.push(disc(corners[0], 5.0, Ink::Text));
        // The sizes of the nine numbers, as squares. Rows u, c, t from the top.
        let mut cells = vec![];
        for (r, row) in self.v.iter().enumerate() {
            for (c, z) in row.iter().enumerate() {
                let size = z[0].hypot(z[1]);
                let (x, y, h) = (c as f64, 2.0 - r as f64, 0.42 * size.sqrt());
                cells.push(gp_scene::Prim::Area {
                    pts: vec![[x - h, y - h], [x + h, y - h], [x + h, y + h], [x - h, y + h]],
                    ink: if r == 1 { Ink::Muted } else { inks[c] },
                    alpha: 0.55,
                });
                cells.push(label([x, y - 0.06], format!("{size:.3}"), Ink::Text));
            }
        }
        for (i, (q, p)) in ["up", "charm", "top"].into_iter().zip(names).enumerate() {
            cells.push(label([-0.9, 2.0 - i as f64 - 0.06], q, Ink::Muted));
            cells.push(label([i as f64, 2.62], p, Ink::Muted));
        }
        Frame {
            t,
            panels: vec![
                stage("Three arrows, one for each lower quark", [-1.6, -1.1, 1.6, 1.3], prims),
                stage("Strength of each change. The area is the size.", [-1.3, -0.6, 2.6, 2.9], cells),
            ],
            readouts: vec![
                readout("Area × 2", 1e5 * self.j.abs(), "×10⁻⁵"),
                readout("Up to strange", self.v[0][1][0], ""),
                readout("Up to bottom", self.v[0][2][0].hypot(self.v[0][2][1]), ""),
                readout("Charm to bottom", self.v[1][2][0], ""),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let most = {
            let s = |z: C| z[0].hypot(z[1]);
            let (s13, c13) = (s(self.v[0][2]), (1.0 - s(self.v[0][2]).powi(2)).sqrt());
            let (s12, s23) = (s(self.v[0][1]) / c13, s(self.v[1][2]) / c13);
            s12 * (1.0 - s12 * s12).sqrt() * s23 * (1.0 - s23 * s23).sqrt() * s13 * c13 * c13
        };
        vec![chart(
            "Difference of matter and antimatter against phase",
            "phase (°)",
            "area × 2 (×10⁻⁵)",
            vec![
                series("All phases", Ink::Tertiary, curve(0.0, 180.0, 120, |d| 1e5 * most * d.to_radians().sin())),
                series("Now", Ink::Muted, vec![[0.0, 1e5 * self.j.abs()], [180.0, 1e5 * self.j.abs()]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let mut unitary: f64 = 0.0;
        for a in 0..3 {
            for b in 0..3 {
                let s = (0..3).fold([0.0; 2], |s, k| add(s, mul(conj(self.v[k][a]), self.v[k][b])));
                unitary = unitary.max((s[0] - f64::from(u8::from(a == b))).hypot(s[1]));
            }
        }
        let sum = self.sides.iter().fold([0.0; 2], |s, z| add(s, *z));
        let [a, b, _] = self.sides;
        let area = (a[0] * b[1] - a[1] * b[0]).abs();
        vec![
            proved("The matrix keeps probability", "standParamAsMatrix_unitary", unitary, 1e-14),
            proved("The arrows close", "CKMMatrix.tRow_uRow_orthog", sum[0].hypot(sum[1]), 1e-14),
            standard("Twice the area is the Jarlskog number", (area - self.j.abs()).abs(), 1e-15),
        ]
    }
}
