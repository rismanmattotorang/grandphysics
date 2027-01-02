use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "Optics.Interface.SnellGeometry";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "glass-surface",
            title: "Light at a surface",
            domain: Domain::Waves,
            idea: "Where glass begins, light splits in two. Nothing is lost: the two parts always add up to one.",
            explore: &[
                "Choose light that swings in the plane, and set 56°. Nothing comes back. Polarized sunglasses use this angle.",
                "Swap the two indices, so that light leaves the glass. Beyond 42° all of it is reflected.",
                "Make the indices equal. The surface disappears.",
            ],
            equation: r"n_1\sin\theta_1 = n_2\sin\theta_2",
            duration: 8.0,
        },
        vec![
            param("n1", "n₁", "Index above", "", [1.0, 2.5, 0.05], 1.0),
            param("n2", "n₂", "Index below", "", [1.0, 2.5, 0.05], 1.5),
            param("angle", "θ₁", "Angle of arrival", "°", [0.0, 88.0, 1.0], 40.0),
            choice("pol", "Light swings", &["Across the plane (s)", "In the plane (p)"]),
        ],
        vec![
            defines(NS, "Two angles that satisfy Snell's law."),
            defines(&format!("{NS}.reflectionCoeff"), "Fresnel's formulas for the reflected amplitude."),
            defines(&format!("{NS}.transmittance"), "The share of the energy that goes through."),
            checks(&format!("{NS}.reflectance_add_transmittance"), "The two shares add up to one."),
            checks(&format!("{NS}.reflectance_p_eq_zero_of_brewster"), "No p light is reflected at Brewster's angle."),
        ],
    )
}

struct Surface {
    n1: f64,
    n2: f64,
    angle: f64,
    p: bool,
}

pub fn open(p: &Params, _: f64) -> Box<dyn Scene> {
    Box::new(Surface { n1: p["n1"], n2: p["n2"], angle: p["angle"].to_radians(), p: p["pol"] == 1.0 })
}

impl Surface {
    /// Angle below the surface, or `None` when no light can go through.
    fn below(&self, angle: f64) -> Option<f64> {
        let s = self.n1 * angle.sin() / self.n2;
        (s < 1.0).then(|| s.asin())
    }
    /// Amplitudes of the reflected and the transmitted wave.
    fn amplitudes(&self, angle: f64, p: bool) -> Option<(f64, f64)> {
        let (c1, c2) = (angle.cos(), self.below(angle)?.cos());
        let (n1, n2) = (self.n1, self.n2);
        Some(if p {
            let d = n2 * c1 + n1 * c2;
            ((n2 * c1 - n1 * c2) / d, 2.0 * n1 * c1 / d)
        } else {
            let d = n1 * c1 + n2 * c2;
            ((n1 * c1 - n2 * c2) / d, 2.0 * n1 * c1 / d)
        })
    }
    /// Shares of the energy.
    fn shares(&self, angle: f64, p: bool) -> [f64; 2] {
        match (self.amplitudes(angle, p), self.below(angle)) {
            (Some((r, t)), Some(b)) => [r * r, self.n2 * b.cos() / (self.n1 * angle.cos()) * t * t],
            _ => [1.0, 0.0],
        }
    }
    fn brewster(&self) -> f64 {
        (self.n2 / self.n1).atan()
    }
}

impl Scene for Surface {
    fn frame(&self, t: f64) -> Frame {
        let [back, through] = self.shares(self.angle, self.p);
        let (s, c) = self.angle.sin_cos();
        let mut prims = vec![
            gp_scene::Prim::Area {
                pts: vec![[-2.0, -1.5], [2.0, -1.5], [2.0, 0.0], [-2.0, 0.0]],
                ink: Ink::Primary,
                alpha: 0.05 + 0.1 * (self.n2 - 1.0),
            },
            gp_scene::Prim::Area {
                pts: vec![[-2.0, 0.0], [2.0, 0.0], [2.0, 1.5], [-2.0, 1.5]],
                ink: Ink::Primary,
                alpha: 0.05 + 0.1 * (self.n1 - 1.0),
            },
            line(vec![[-2.0, 0.0], [2.0, 0.0]], Ink::Muted, 1.5),
            dashed(vec![[0.0, -1.5], [0.0, 1.5]], Ink::Faint, 1.0),
        ];
        // Each ray: a unit direction, its start, its index and its share. Crests move at speed 1/n.
        let mut ray = |from: [f64; 2], d: [f64; 2], n: f64, share: f64, ink: Ink, start: f64| {
            if share < 1e-4 {
                return;
            }
            let end = [from[0] + 1.45 * d[0], from[1] + 1.45 * d[1]];
            prims.push(line(vec![from, end], ink, 0.5 + 5.5 * share.sqrt()));
            let gap = 0.45 / n;
            let mut x = (start + 0.4 * t / n).rem_euclid(gap);
            while x < 1.45 {
                let (at, w) = ([from[0] + x * d[0], from[1] + x * d[1]], 0.13);
                prims.push(line(
                    vec![[at[0] - w * d[1], at[1] + w * d[0]], [at[0] + w * d[1], at[1] - w * d[0]]],
                    ink,
                    2.0,
                ));
                x += gap;
            }
        };
        // The phase at the surface agrees for all three, so the crests meet there.
        ray([-1.45 * s, 1.45 * c], [s, -c], self.n1, 1.0, Ink::Warm, -1.45);
        ray([0.0, 0.0], [s, c], self.n1, back, Ink::Secondary, 0.0);
        if let Some(b) = self.below(self.angle) {
            ray([0.0, 0.0], [b.sin(), -b.cos()], self.n2, through, Ink::Primary, 0.0);
        }
        prims.push(label([-1.6, 1.35], format!("n₁ = {:.2}", self.n1), Ink::Text));
        prims.push(label([-1.6, -1.4], format!("n₂ = {:.2}", self.n2), Ink::Text));
        let below = self.below(self.angle).map_or(90.0, f64::to_degrees);
        Frame {
            t,
            panels: vec![stage("Thickness shows the amplitude", [-2.0, -1.5, 2.0, 1.5], prims)],
            readouts: vec![
                readout("Reflected", 100.0 * back, "%"),
                readout("Goes through", 100.0 * through, "%"),
                readout("Angle below", below, "°"),
                readout("Brewster's angle", self.brewster().to_degrees(), "°"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let over = |p: bool| curve(0.0, 89.0, 178, |d| 100.0 * self.shares(d.to_radians(), p)[0]);
        let here = self.angle.to_degrees();
        vec![chart(
            "Reflected share against angle",
            "angle of arrival (°)",
            "reflected (%)",
            vec![
                series("Across the plane (s)", Ink::Primary, over(false)),
                series("In the plane (p)", Ink::Secondary, over(true)),
                series("Now", Ink::Muted, vec![[here, 0.0], [here, 100.0]]),
            ],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let sum = (0..=88)
            .flat_map(|d| [false, true].map(|p| self.shares(f64::from(d).to_radians(), p)))
            .map(|[r, t]| (r + t - 1.0).abs())
            .fold(0.0, f64::max);
        let mut laws = vec![
            proved(
                "Reflected and transmitted light add up",
                &format!("{NS}.reflectance_add_transmittance"),
                sum,
                1e-12,
            ),
            proved(
                "No p light returns at Brewster's angle",
                &format!("{NS}.reflectance_p_eq_zero_of_brewster"),
                self.shares(self.brewster(), true)[0],
                1e-12,
            ),
        ];
        // Fermat: on the real path, moving the crossing point does not change the travel time to first order.
        if let Some(b) = self.below(self.angle) {
            let (x, y) = (self.angle.tan(), b.tan());
            let time = |m: f64| self.n1 * (x + m).hypot(1.0) + self.n2 * (y - m).hypot(1.0);
            let h = 1e-5;
            laws.push(standard("The path takes the least time", ((time(h) - time(-h)) / (2.0 * h)).abs(), 1e-8));
        }
        laws
    }
}
