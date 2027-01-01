use crate::{Scene, sketch::*};
use gp_scene::{Chart, Domain, Frame, Ink, LawCheck, Params, SceneSpec};

const NS: &str = "SpecialRelativity.InstantaneousTwinParadox";

pub fn spec() -> SceneSpec {
    crate::sketch::spec(
        About {
            id: "twin-paradox",
            title: "Twin paradox",
            domain: Domain::Relativity,
            idea: "Your clock measures the length of your own path through spacetime, and bent paths are shorter.",
            explore: &[
                "Set the speed to 0.8c and the trip to 15 years. The traveller ages 9.",
                "Push toward light speed. The traveller barely ages.",
                "Set the speed to zero. The two clocks agree.",
            ],
            equation: r"\Delta\tau = \Delta t\,\sqrt{1 - v^2/c^2}",
            duration: 10.0,
        },
        vec![
            param("v", "v", "Traveller's speed", "c", [0.0, 0.99, 0.01], 0.8),
            param("years", "T", "Trip length at home", "yr", [2.0, 30.0, 1.0], 15.0),
        ],
        vec![
            defines(&format!("{NS}.properTimeTwinA"), "Time on the clock that stays."),
            defines(&format!("{NS}.properTimeTwinB"), "Time on the clock that travels."),
            checks(&format!("{NS}.ageGap_nonneg"), "The traveller is never the older one."),
            checks(&format!("{NS}.example1_ageGap"), "At 0.8c over 15 years the gap is 6 years."),
        ],
    )
}

struct Twins {
    v: f64,
    years: f64,
    duration: f64,
}

pub fn open(p: &Params, duration: f64) -> Box<dyn Scene> {
    Box::new(Twins { v: p["v"], years: p["years"], duration })
}

/// Minkowski length of a straight worldline, c = 1.
fn proper(dt: f64, dx: f64) -> f64 {
    (dt * dt - dx * dx).max(0.0).sqrt()
}

impl Twins {
    fn traveller(&self, t: f64) -> f64 {
        self.v * t.min(self.years - t)
    }
    fn age(&self, t: f64) -> f64 {
        let half = self.years / 2.0;
        let turn = half.min(t);
        proper(turn, self.v * turn) + proper(t - turn, self.v * (t - turn))
    }
}

impl Scene for Twins {
    fn frame(&self, t: f64) -> Frame {
        let now = self.years * (t / (0.85 * self.duration)).clamp(0.0, 1.0);
        let (x, half) = (self.traveller(now), self.years / 2.0);
        let mut prims = vec![
            dashed(vec![[0.0, 0.0], [half, half]], Ink::Warm, 1.0),
            label([half * 0.92, half * 1.03], "light", Ink::Warm),
            line(vec![[0.0, 0.0], [0.0, now]], Ink::Secondary, 3.0),
        ];
        let mut path = vec![[0.0, 0.0]];
        if now > half {
            path.push([self.v * half, half]);
        }
        path.push([x, now]);
        prims.push(line(path, Ink::Primary, 3.0));
        // One tick per year of each twin's own time.
        let rate = (1.0 - self.v * self.v).sqrt();
        let (mut a, mut b) = (vec![], vec![]);
        for y in 1..=self.years as usize {
            let y = y as f64;
            if y <= now {
                a.push([0.0, y]);
            }
            if y / rate <= now {
                b.push([self.traveller(y / rate), y / rate]);
            }
        }
        prims.push(gp_scene::Prim::Dots { pts: a, r: 4.0, ink: Ink::Secondary });
        prims.push(gp_scene::Prim::Dots { pts: b, r: 4.0, ink: Ink::Primary });
        prims.push(disc([0.0, now], 8.0, Ink::Secondary));
        prims.push(disc([x, now], 8.0, Ink::Primary));
        Frame {
            t,
            panels: vec![graph(
                "Spacetime diagram",
                [-0.12 * half, 0.0, 1.1 * half, self.years * 1.05],
                ["distance (light-years)", "time at home (years)"],
                prims,
            )],
            readouts: vec![
                readout("Home twin's age", now, "yr"),
                readout("Traveller's age", self.age(now), "yr"),
                readout("Age gap", now - self.age(now), "yr"),
            ],
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        vec![chart(
            "Age gap against speed",
            "speed (c)",
            "age gap (yr)",
            vec![series(
                "Gap after the trip",
                Ink::Primary,
                curve(0.0, 0.995, 160, |v| self.years * (1.0 - (1.0 - v * v).sqrt())),
            )],
        )]
    }

    fn checks(&self) -> Vec<LawCheck> {
        let gap = self.years - self.age(self.years);
        let example = Twins { v: 0.8, years: 15.0, duration: 1.0 };
        vec![
            proved("The age gap is never negative", &format!("{NS}.ageGap_nonneg"), (-gap).max(0.0), 1e-12),
            proved(
                "PhysLib's worked example gives 6 years",
                &format!("{NS}.example1_ageGap"),
                (15.0 - example.age(15.0) - 6.0).abs(),
                1e-12,
            ),
        ]
    }
}
