//! Physics models and the deterministic frame renderer.
//!
//! Every scene is a pure function of `(parameters, time)`: opening a scene
//! precomputes what it needs, and `frame(t)` never mutates state. Scrubbing,
//! replay and side-by-side renderers therefore always agree.

mod challenges;
pub mod calc;
pub mod dsl;
pub mod integrate;
mod scenes;
mod sketch;

use gp_scene::{Challenge, Chart, Compare, Frame, Guess, LawCheck, Params, Readout, SceneSpec, Verdict};

pub trait Scene: Send {
    fn frame(&self, t: f64) -> Frame;
    fn charts(&self) -> Vec<Chart>;
    fn checks(&self) -> Vec<LawCheck>;
}

struct Entry {
    spec: fn() -> SceneSpec,
    open: fn(&Params, f64) -> Box<dyn Scene>,
}

impl Entry {
    fn spec(&self) -> SceneSpec {
        let mut spec = (self.spec)();
        spec.challenge = challenges::of(&spec.id);
        spec
    }
}

const SCENES: &[Entry] = &[
    Entry { spec: scenes::oscillator::spec, open: scenes::oscillator::open },
    Entry { spec: scenes::damped::spec, open: scenes::damped::open },
    Entry { spec: scenes::pendulum::spec, open: scenes::pendulum::open },
    Entry { spec: scenes::wagon::spec, open: scenes::wagon::open },
    Entry { spec: scenes::units::spec, open: scenes::units::open },
    Entry { spec: scenes::least_action::spec, open: scenes::least_action::open },
    Entry { spec: scenes::double_pendulum::spec, open: scenes::double_pendulum::open },
    Entry { spec: scenes::orbit::spec, open: scenes::orbit::open },
    Entry { spec: scenes::hohmann::spec, open: scenes::hohmann::open },
    Entry { spec: scenes::rigid_body::spec, open: scenes::rigid_body::open },
    Entry { spec: scenes::galaxy::spec, open: scenes::galaxy::open },
    Entry { spec: scenes::nozzle::spec, open: scenes::nozzle::open },
    Entry { spec: scenes::wave::spec, open: scenes::wave::open },
    Entry { spec: scenes::fresnel::spec, open: scenes::fresnel::open },
    Entry { spec: scenes::charges::spec, open: scenes::charges::open },
    Entry { spec: scenes::em_wave::spec, open: scenes::em_wave::open },
    Entry { spec: scenes::plasma::spec, open: scenes::plasma::open },
    Entry { spec: scenes::quantum_oscillator::spec, open: scenes::quantum_oscillator::open },
    Entry { spec: scenes::barrier::spec, open: scenes::barrier::open },
    Entry { spec: scenes::hydrogen::spec, open: scenes::hydrogen::open },
    Entry { spec: scenes::qubit::spec, open: scenes::qubit::open },
    Entry { spec: scenes::guessing::spec, open: scenes::guessing::open },
    Entry { spec: scenes::data_processing::spec, open: scenes::data_processing::open },
    Entry { spec: scenes::many_copies::spec, open: scenes::many_copies::open },
    Entry { spec: scenes::channel::spec, open: scenes::channel::open },
    Entry { spec: scenes::entangled::spec, open: scenes::entangled::open },
    Entry { spec: scenes::blackbody::spec, open: scenes::blackbody::open },
    Entry { spec: scenes::ideal_gas::spec, open: scenes::ideal_gas::open },
    Entry { spec: scenes::piston::spec, open: scenes::piston::open },
    Entry { spec: scenes::maxwell::spec, open: scenes::maxwell::open },
    Entry { spec: scenes::two_state::spec, open: scenes::two_state::open },
    Entry { spec: scenes::message::spec, open: scenes::message::open },
    Entry { spec: scenes::spacetime::spec, open: scenes::spacetime::open },
    Entry { spec: scenes::twins::spec, open: scenes::twins::open },
    Entry { spec: scenes::spinor::spec, open: scenes::spinor::open },
    Entry { spec: scenes::natural_units::spec, open: scenes::natural_units::open },
    Entry { spec: scenes::expansion::spec, open: scenes::expansion::open },
    Entry { spec: scenes::tight_binding::spec, open: scenes::tight_binding::open },
    Entry { spec: scenes::ising::spec, open: scenes::ising::open },
    Entry { spec: scenes::higgs::spec, open: scenes::higgs::open },
    Entry { spec: scenes::quarks::spec, open: scenes::quarks::open },
    Entry { spec: scenes::anomaly::spec, open: scenes::anomaly::open },
    Entry { spec: scenes::massive_wave::spec, open: scenes::massive_wave::open },
    Entry { spec: scenes::gauge::spec, open: scenes::gauge::open },
    Entry { spec: scenes::wick::spec, open: scenes::wick::open },
    Entry { spec: scenes::fluxes::spec, open: scenes::fluxes::open },
];

/// The built-in scenes, in teaching order.
pub fn catalog() -> Vec<SceneSpec> {
    SCENES.iter().map(Entry::spec).collect()
}

/// Opens a built-in scene. Parameters are sanitized, so any map is accepted.
pub fn open(id: &str, params: &Params) -> Option<(SceneSpec, Box<dyn Scene>)> {
    SCENES.iter().find_map(|e| {
        let spec = e.spec();
        (spec.id == id).then(|| {
            let scene = (e.open)(&spec.sanitize(params), spec.duration);
            (spec, scene)
        })
    })
}

/// Where a scene comes from: a built-in id, or the text of a scene file.
#[derive(Clone, Copy, Debug)]
pub enum Source<'a> {
    Id(&'a str),
    File(&'a str),
}

impl Source<'_> {
    pub fn open(self, params: &Params) -> Result<(SceneSpec, Box<dyn Scene>), String> {
        match self {
            Source::Id(id) => open(id, params).ok_or_else(|| format!("no scene named {id:?}")),
            Source::File(text) => dsl::open(text, params),
        }
    }
}

/// One run reduced to its numbers: the readings at `t`, and the law that is
/// closest to its tolerance as a fraction of it.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Sample {
    pub readouts: Vec<Readout>,
    pub worst_law: f64,
}

pub fn sample(source: Source, params: &Params, t: f64) -> Result<Sample, String> {
    let (_, scene) = source.open(params)?;
    let worst = |c: &LawCheck| if c.residual == 0.0 { 0.0 } else { c.residual / c.tolerance };
    Ok(Sample { readouts: scene.frame(t).readouts, worst_law: scene.checks().iter().map(worst).fold(0.0, f64::max) })
}

/// Runs both settings of a scene's challenge and finds the option that is right.
pub fn judge(source: Source, challenge: &Challenge) -> Result<Verdict, String> {
    let read = |p: &Params| -> Result<(f64, String), String> {
        let found = sample(source, p, challenge.at)?.readouts.into_iter().find(|r| r.label == challenge.reading);
        found.map(|r| (r.value, r.unit)).ok_or_else(|| format!("no reading named {:?}", challenge.reading))
    };
    let mut changed = challenge.from.clone();
    changed.extend(challenge.to.clone());
    let ((before, unit), (after, _)) = (read(&challenge.from)?, read(&changed)?);
    let result = match challenge.compare {
        Compare::Ratio => after / before,
        Compare::Difference => after - before,
    };
    let holds = |g: &Guess| (g.range[0]..=g.range[1]).contains(&result);
    let right: Vec<usize> = (0..challenge.options.len()).filter(|i| holds(&challenge.options[*i])).collect();
    match right[..] {
        [right] => Ok(Verdict { before, after, unit, right }),
        _ => Err(format!("the result {result} fits {} options, and it has to fit exactly one", right.len())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gp_scene::Prim;

    #[test]
    fn specs_are_valid_and_unique() {
        let specs = catalog();
        for (i, s) in specs.iter().enumerate() {
            s.validate().unwrap_or_else(|e| panic!("{}: {e}", s.id));
            assert!(!s.lean.is_empty(), "{} cites no Lean declaration", s.id);
            assert!(specs[..i].iter().all(|o| o.id != s.id));
        }
    }

    /// Every slider is pushed to both ends on its own, for every scene.
    fn corner_cases(s: &SceneSpec) -> Vec<Params> {
        let mut all = vec![s.defaults()];
        for p in &s.params {
            for v in [p.min, p.max] {
                let mut q = s.defaults();
                q.insert(p.id.clone(), v);
                all.push(q);
            }
        }
        all
    }

    #[test]
    fn laws_hold_and_frames_are_finite_across_the_parameter_range() {
        for spec in catalog() {
            for params in corner_cases(&spec) {
                let (_, scene) = open(&spec.id, &params).unwrap();
                let checks = scene.checks();
                assert!(!checks.is_empty(), "{} checks no law", spec.id);
                for c in checks {
                    assert!(
                        c.holds(),
                        "{} {params:?}: {} residual {:e} > {:e}",
                        spec.id,
                        c.law,
                        c.residual,
                        c.tolerance
                    );
                    if let Some(name) = &c.lean {
                        assert!(spec.lean.iter().any(|l| &l.name == name), "{}: {name} is not cited", spec.id);
                    }
                }
                for k in 0..=4 {
                    let f = scene.frame(spec.duration * f64::from(k) / 4.0);
                    assert!(f.readouts.iter().all(|r| r.value.is_finite()), "{} readout", spec.id);
                    for p in f.panels.iter().flat_map(|p| &p.prims) {
                        let pts: Vec<[f64; 2]> = match p {
                            Prim::Line { pts, .. } | Prim::Area { pts, .. } | Prim::Dots { pts, .. } => pts.clone(),
                            Prim::Disc { c, .. } => vec![*c],
                            Prim::Arrow { from, to, .. } => vec![*from, *to],
                            Prim::Label { at, .. } => vec![*at],
                            Prim::Field { rect, nx, v, .. } => {
                                assert!(*nx > 0 && v.len() % nx == 0, "{} field", spec.id);
                                vec![[rect[0], rect[1]], [rect[2], rect[3]]]
                            }
                        };
                        assert!(pts.iter().flatten().all(|v| v.is_finite()), "{} {params:?} non-finite", spec.id);
                    }
                }
                for c in scene.charts() {
                    assert!(c.series.iter().flat_map(|s| &s.pts).flatten().all(|v| v.is_finite()), "{}", spec.id);
                }
            }
        }
    }

    #[test]
    fn every_challenge_has_one_right_answer() {
        let mut first = 0;
        for spec in catalog() {
            let c = spec.challenge.as_ref().unwrap_or_else(|| panic!("{} has no challenge", spec.id));
            let v = judge(Source::Id(&spec.id), c).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
            println!("{}: {} -> {} {} = {}", spec.id, v.before, v.after, v.unit, c.options[v.right].text);
            first += usize::from(v.right == 0);
        }
        // A learner must not be able to win by always taking the first option.
        assert!(first <= catalog().len() / 2, "{first} right answers come first");
    }

    #[test]
    fn frames_are_pure() {
        for spec in catalog() {
            let (_, s) = open(&spec.id, &spec.defaults()).unwrap();
            let a = s.frame(1.0);
            s.frame(3.0);
            assert_eq!(a, s.frame(1.0), "{}", spec.id);
        }
    }

    /// A clock can be off by a little at both ends of a run.
    #[test]
    fn a_time_just_outside_the_run_draws_a_frame() {
        for spec in catalog() {
            let (_, s) = open(&spec.id, &spec.defaults()).unwrap();
            for t in [-0.02, spec.duration, spec.duration + 0.1] {
                assert!(!s.frame(t).panels.is_empty() || !s.frame(t).cloud.is_empty(), "{} at {t}", spec.id);
            }
        }
    }
}
