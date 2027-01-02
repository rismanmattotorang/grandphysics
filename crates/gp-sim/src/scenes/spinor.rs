use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};
use std::f64::consts::TAU;

const NS: &str = "Lorentz.SL2C";
const LAST: f64 = 12.0;

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "turn-twice",
            title: "Turn twice to come back",
            domain: Domain::Relativity,
            idea: "Turn an electron or a neutron once around and it is not back. Its wave has changed sign, and a second turn repairs it.",
            explore: &[
                "Stop at one full turn. The arrow is back, the hand on the right points the other way, and the light is out.",
                "Set two turns. Only now everything is as at the start.",
                "Tilt the axis. The arrow moves on another circle, and the sign does not care.",
            ],
            equation: r"\begin{gathered} M(\varphi) = e^{-i\varphi\,\hat n\cdot\vec\sigma/2} \\ M(2\pi) = -1, \quad R(2\pi) = 1 \end{gathered}",
            duration: LAST,
        },
        vec![
            param("turns", "N", "Turns in 12 seconds", "", [0.0, 4.0, 0.25], 2.0),
            param("tilt", "α", "Tilt of the axis", "°", [0.0, 180.0, 5.0], 30.0),
        ],
        vec![
            defines(&format!("{NS}.toLorentzGroup"), "Each 2 × 2 matrix gives a rotation or a boost."),
            checks(&format!("{NS}.toLorentzGroup_neg_one"), "−1 gives the rotation that does nothing."),
            checks(&format!("{NS}.toLorentzGroup_eq_one_iff"), "Only 1 and −1 do, so there are two for each rotation."),
            checks(&format!("{NS}.cayleyKleinRotation_inr_inr"), "The rotation, written with the two numbers a and b."),
        ],
    )
}

type Complex = [f64; 2];
type Matrix = [[f64; 3]; 3];

struct Turning {
    turns: f64,
    axis: [f64; 3],
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    let (s, c) = p["tilt"].to_radians().sin_cos();
    Box::new(Turning { turns: p["turns"], axis: [s, 0.0, c] })
}

fn mul(a: Complex, b: Complex) -> Complex {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

/// PhysLib's matrix for the Cayley–Klein numbers a and b.
fn rotation(a: Complex, b: Complex) -> Matrix {
    let (aa, bb, ab) = (mul(a, a), mul(b, b), mul(a, b));
    let cross = mul(a, [b[0], -b[1]]);
    let size = |z: Complex| z[0] * z[0] + z[1] * z[1];
    [
        [aa[0] - bb[0], aa[1] - bb[1], 2.0 * cross[0]],
        [-aa[1] - bb[1], aa[0] + bb[0], -2.0 * cross[1]],
        [-2.0 * ab[0], -2.0 * ab[1], size(a) - size(b)],
    ]
}

/// The same rotation from the axis and the angle, by Rodrigues' formula.
fn rodrigues(n: [f64; 3], angle: f64) -> Matrix {
    let (s, c) = angle.sin_cos();
    let cross = [[0.0, -n[2], n[1]], [n[2], 0.0, -n[0]], [-n[1], n[0], 0.0]];
    std::array::from_fn(|i| {
        std::array::from_fn(|j| f64::from(u8::from(i == j)) * c + (1.0 - c) * n[i] * n[j] + s * cross[i][j])
    })
}

fn apart(a: &Matrix, b: &Matrix) -> f64 {
    (0..9).map(|k| (a[k / 3][k % 3] - b[k / 3][k % 3]).abs()).fold(0.0, f64::max)
}

impl Turning {
    fn angle(&self, t: f64) -> f64 {
        TAU * self.turns * (t / LAST).clamp(0.0, 1.0)
    }
    /// The first column of exp(−iφ n·σ/2), which fixes the whole matrix.
    fn numbers(&self, angle: f64) -> (Complex, Complex) {
        let (s, c) = (0.5 * angle).sin_cos();
        let n = self.axis;
        ([c, -s * n[2]], [s * n[1], -s * n[0]])
    }
}

/// One beam goes through the turning magnet, the other does not. This is the light where they meet.
fn brightness(angle: f64) -> f64 {
    0.5 * (1.0 + (0.5 * angle).cos())
}

impl Scene for Turning {
    fn frame(&self, t: f64) -> Frame {
        let angle = self.angle(t);
        let (a, b) = self.numbers(angle);
        let m = rotation(a, b);
        let see = |p: [f64; 3]| project(p, 0.5, 0.35);
        // The arrow starts a right angle away from the axis.
        let start = [self.axis[2], 0.0, -self.axis[0]];
        let turned = |m: &Matrix| -> [f64; 3] { std::array::from_fn(|i| (0..3).map(|j| m[i][j] * start[j]).sum()) };
        let path = |to: f64, n: usize| -> Vec<[f64; 2]> {
            curve(0.0, to, n, |u| u).iter().map(|p| see(turned(&rodrigues(self.axis, p[0])))).collect()
        };
        let tip = see(turned(&m));
        let n = self.axis;
        let body = vec![
            line(circle([0.0, 0.0], 1.0), Ink::Faint, 1.0),
            line(path(TAU, 96), Ink::Muted, 1.0),
            dashed(vec![see(n.map(|x| -1.15 * x)), see(n.map(|x| 1.15 * x))], Ink::Muted, 1.5),
            line(path(angle.min(TAU), 96), Ink::Secondary, 2.0),
            disc(see(start), 4.0, Ink::Muted),
            arrow([0.0, 0.0], tip, Ink::Primary),
            disc(tip, 6.0, Ink::Primary),
        ];
        // The factor e^(−iφ/2) of a spin along the axis.
        let (s, c) = (0.5 * angle).sin_cos();
        let hand = [c, -s];
        let swept = (0..=120).map(|i| {
            let u = 0.5 * angle * f64::from(i) / 120.0;
            let r = 0.45 + 0.03 * u / TAU;
            [r * u.cos(), -r * u.sin()]
        });
        let mut clock = vec![
            line(circle([0.0, 0.0], 1.0), Ink::Muted, 1.5),
            line(swept.collect(), Ink::Secondary, 2.0),
            arrow([0.0, 0.0], hand, Ink::Primary),
            disc(hand, 6.0, Ink::Primary),
            label([1.18, 0.0], "+1", Ink::Text),
            label([-1.18, 0.0], "−1", Ink::Text),
        ];
        let light = brightness(angle);
        clock.push(gp_scene::Prim::Area { pts: circle([0.0, -1.45], 0.2), ink: Ink::Warm, alpha: light });
        clock.push(line(circle([0.0, -1.45], 0.2), Ink::Muted, 1.5));
        Frame {
            t,
            panels: vec![
                stage("The direction", [-1.35, -1.75, 1.35, 1.3], body),
                stage("The wave, and the light where it meets a beam at rest", [-1.35, -1.75, 1.35, 1.3], clock),
            ],
            readouts: vec![
                readout("Turned by", angle.to_degrees(), "°"),
                readout("Factor of the wave, real part", hand[0], ""),
                readout("Light where the beams meet", 100.0 * light, "%"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |f: &dyn Fn(f64) -> f64| curve(0.0, LAST, 240, |t| f(self.angle(t)));
        vec![timeline(
            "The arrow comes back once for each turn, the light once for two",
            "value",
            vec![
                series("Direction, as at the start", Ink::Secondary, over(&f64::cos)),
                series("Light where the beams meet", Ink::Primary, over(&brightness)),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let angles = || (0..=96).map(|i| 2.0 * TAU * f64::from(i) / 96.0);
        let neg = |z: Complex| [-z[0], -z[1]];
        let signs = angles()
            .map(|f| {
                let (a, b) = self.numbers(f);
                apart(&rotation(a, b), &rotation(neg(a), neg(b)))
            })
            .fold(0.0, f64::max);
        let same = angles()
            .map(|f| {
                let (a, b) = self.numbers(f);
                apart(&rotation(a, b), &rodrigues(self.axis, f))
            })
            .fold(0.0, f64::max);
        let (a, b) = self.numbers(TAU);
        let once = [a[0] + 1.0, a[1], b[0], b[1]].iter().fold(0.0, |m: f64, x| m.max(x.abs()));
        vec![
            proved("Both signs give the same rotation", &format!("{NS}.toLorentzGroup_neg_one"), signs, 1e-14),
            proved(
                "The numbers a and b give the rotation about the axis",
                &format!("{NS}.cayleyKleinRotation_inr_inr"),
                same,
                1e-14,
            ),
            standard("One full turn gives −1", once, 1e-14),
        ]
    }
}
