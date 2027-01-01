//! The Scene IR: the contract between Lean, Rust and React.
//!
//! A [`SceneSpec`] says what a scene is and which Lean declarations it stands
//! on. A [`Frame`] is the picture at one instant as a list of primitives in
//! world coordinates. Both renderers (GPUI and React) draw the same frames, so
//! the physics lives in exactly one place.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCENE_SCHEMA: &str = "grandphysics.scene/1";

pub type Params = BTreeMap<String, f64>;
pub type Point = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Domain {
    Mechanics,
    Waves,
    Quantum,
    Thermal,
    Relativity,
    CondensedMatter,
    Electromagnetism,
    Particles,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamSpec {
    pub id: String,
    pub symbol: String,
    pub label: String,
    #[serde(default)]
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
    /// When non-empty the parameter is a choice; the value is the index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

/// How a scene uses a Lean declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The simulated quantity is this definition, transcribed to `f64`.
    Defines,
    /// A proved statement that the running simulation is checked against.
    Checks,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeanRef {
    pub name: String,
    pub role: Role,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneSpec {
    pub schema: String,
    pub id: String,
    pub title: String,
    pub domain: Domain,
    /// One sentence a learner can hold on to.
    pub idea: String,
    /// What to try with the sliders.
    pub explore: Vec<String>,
    /// The governing equation in TeX.
    pub equation: String,
    /// Seconds of scene time in one loop.
    pub duration: f64,
    pub params: Vec<ParamSpec>,
    pub lean: Vec<LeanRef>,
    /// A question to answer before the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<Challenge>,
}

/// How a challenge compares the two runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compare {
    /// The reading after the change, divided by the one before.
    Ratio,
    /// The reading after the change, minus the one before.
    Difference,
}

/// A prediction to make before the simulator answers.
///
/// Nobody writes down which option is right. The simulator runs both settings,
/// and the right option is the one whose range holds the result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub ask: String,
    /// Settings of the first run. Missing ones take their default.
    #[serde(default)]
    pub from: Params,
    /// What the second run changes.
    pub to: Params,
    /// The label of the reading to compare, and the time to read it.
    pub reading: String,
    pub at: f64,
    pub compare: Compare,
    pub options: Vec<Guess>,
    /// The reason, shown after the answer.
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guess {
    pub text: String,
    /// The results that make this option right, both ends included.
    pub range: [f64; 2],
}

/// What the simulator says about a challenge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub before: f64,
    pub after: f64,
    pub unit: String,
    /// The index of the right option.
    pub right: usize,
}

impl SceneSpec {
    pub fn defaults(&self) -> Params {
        self.params.iter().map(|p| (p.id.clone(), p.default)).collect()
    }

    /// Fills gaps with defaults, clamps to range, drops unknown or non-finite
    /// values. The result is always a legal input to the simulator.
    pub fn sanitize(&self, given: &Params) -> Params {
        self.params
            .iter()
            .map(|p| {
                let v = given.get(&p.id).copied().filter(|v| v.is_finite()).unwrap_or(p.default);
                (p.id.clone(), v.clamp(p.min, p.max))
            })
            .collect()
    }

    pub fn validate(&self) -> Result<(), SceneError> {
        let fail = |m: String| Err(SceneError(m));
        if self.schema != SCENE_SCHEMA {
            return fail(format!("schema is {:?}, expected {SCENE_SCHEMA:?}", self.schema));
        }
        let slug = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !slug(&self.id) {
            return fail(format!("id {:?} must be letters, digits, '-' or '_'", self.id));
        }
        if !(self.duration.is_finite() && self.duration > 0.0 && self.duration <= 600.0) {
            return fail("duration must be in (0, 600] seconds".into());
        }
        for (i, p) in self.params.iter().enumerate() {
            let finite = [p.min, p.max, p.step, p.default].iter().all(|v| v.is_finite());
            if !slug(&p.id) || !finite || p.min > p.default || p.default > p.max || p.step <= 0.0 {
                return fail(format!("parameter {:?} has an invalid id, range, step or default", p.id));
            }
            if self.params[..i].iter().any(|q| q.id == p.id) {
                return fail(format!("parameter {:?} is declared twice", p.id));
            }
        }
        if let Some(c) = &self.challenge {
            if let Some(id) = c.from.keys().chain(c.to.keys()).find(|k| self.params.iter().all(|p| &p.id != *k)) {
                return fail(format!("the challenge sets {id:?}, which is not a parameter"));
            }
            if !(2..=5).contains(&c.options.len()) || !(0.0..=self.duration).contains(&c.at) {
                return fail("a challenge has 2 to 5 options and a time inside the run".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneError(pub String);

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SceneError {}

/// Semantic colours. Each front end maps them onto its own theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ink {
    Primary,
    Secondary,
    Tertiary,
    Warm,
    Muted,
    Faint,
    Text,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Prim {
    /// Width is in logical pixels, positions are in world units.
    Line {
        pts: Vec<Point>,
        ink: Ink,
        w: f64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        dash: bool,
    },
    Area {
        pts: Vec<Point>,
        ink: Ink,
        alpha: f64,
    },
    Disc {
        c: Point,
        /// Radius in logical pixels.
        r: f64,
        ink: Ink,
    },
    Dots {
        pts: Vec<Point>,
        r: f64,
        ink: Ink,
    },
    Arrow {
        from: Point,
        to: Point,
        ink: Ink,
        w: f64,
    },
    Label {
        at: Point,
        text: String,
        ink: Ink,
    },
    /// A scalar field on a grid, drawn behind everything else. Whole percents
    /// keep the JSON short and exact.
    Field {
        /// `[x_min, y_min, x_max, y_max]` in world units.
        rect: [f64; 4],
        /// Cells per row.
        nx: usize,
        /// Row by row from the bottom left. `-100` to `100` of full ink.
        v: Vec<i8>,
        /// Ink of positive values and of negative ones.
        inks: [Ink; 2],
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub title: String,
    /// `[x_min, y_min, x_max, y_max]` in world units.
    pub view: [f64; 4],
    /// Keep one world unit the same length on both axes.
    pub equal: bool,
    /// Axis captions; empty hides the axes.
    pub axes: Option<[String; 2]>,
    pub prims: Vec<Prim>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Readout {
    pub label: String,
    pub value: f64,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub t: f64,
    pub panels: Vec<Panel>,
    pub readouts: Vec<Readout>,
    /// Positions in the unit cube for scenes with a 3D stage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cloud: Vec<[f32; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Series {
    pub label: String,
    pub ink: Ink,
    pub pts: Vec<Point>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chart {
    pub title: String,
    pub x: String,
    pub y: String,
    pub series: Vec<Series>,
    /// The horizontal axis is scene time, so players can draw a cursor.
    pub timeline: bool,
}

/// A proved law evaluated on the numbers the simulator actually produced.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LawCheck {
    pub law: String,
    /// The Lean statement behind the law. `None` means it is standard physics
    /// that the library does not state yet, and the UI must say so.
    pub lean: Option<String>,
    pub residual: f64,
    pub tolerance: f64,
}

impl LawCheck {
    pub fn holds(&self) -> bool {
        self.residual <= self.tolerance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> SceneSpec {
        SceneSpec {
            schema: SCENE_SCHEMA.into(),
            id: "x".into(),
            title: "X".into(),
            domain: Domain::Waves,
            idea: String::new(),
            explore: vec![],
            equation: String::new(),
            duration: 1.0,
            params: vec![ParamSpec {
                id: "a".into(),
                symbol: "a".into(),
                label: "A".into(),
                unit: String::new(),
                min: 0.0,
                max: 2.0,
                step: 0.1,
                default: 1.0,
                options: vec![],
            }],
            lean: vec![],
            challenge: Some(Challenge {
                ask: "Which way?".into(),
                from: Params::new(),
                to: [("a".to_string(), 2.0)].into(),
                reading: "A".into(),
                at: 0.0,
                compare: Compare::Ratio,
                options: ["up", "down"].map(|t| Guess { text: t.into(), range: [0.0, 1.0] }).into(),
                why: String::new(),
            }),
        }
    }

    #[test]
    fn sanitize_is_total_and_idempotent() {
        let s = spec();
        for v in [f64::NAN, f64::INFINITY, -5.0, 0.5, 9.0] {
            let p = s.sanitize(&[("a".to_string(), v), ("junk".to_string(), 1.0)].into());
            assert_eq!(p.len(), 1);
            assert!((0.0..=2.0).contains(&p["a"]));
            assert_eq!(s.sanitize(&p), p);
        }
    }

    #[test]
    fn validation_rejects_bad_specs() {
        assert!(spec().validate().is_ok());
        for f in [
            |s: &mut SceneSpec| s.schema = "other".into(),
            |s: &mut SceneSpec| s.duration = f64::NAN,
            |s: &mut SceneSpec| s.params[0].default = 3.0,
            |s: &mut SceneSpec| s.params.push(s.params[0].clone()),
            |s: &mut SceneSpec| s.id = "../x".into(),
            |s: &mut SceneSpec| s.challenge.as_mut().unwrap().at = 2.0,
            |s: &mut SceneSpec| s.challenge.as_mut().unwrap().options.clear(),
            |s: &mut SceneSpec| s.challenge.as_mut().unwrap().to = [("b".to_string(), 1.0)].into(),
        ] {
            let mut s = spec();
            f(&mut s);
            assert!(s.validate().is_err());
        }
    }

    #[test]
    fn json_round_trip() {
        let s = spec();
        assert_eq!(serde_json::from_str::<SceneSpec>(&serde_json::to_string(&s).unwrap()).unwrap(), s);
    }
}
