//! Physics models and the deterministic frame renderer.
//!
//! Every scene is a pure function of `(parameters, time)`: opening a scene
//! precomputes what it needs, and `frame(t)` never mutates state. Scrubbing,
//! replay and side-by-side renderers therefore always agree.

pub mod dsl;
pub mod integrate;
mod scenes;
mod sketch;

use gp_scene::{Chart, Frame, LawCheck, Params, SceneSpec};

pub trait Scene: Send {
    fn frame(&self, t: f64) -> Frame;
    fn charts(&self) -> Vec<Chart>;
    fn checks(&self) -> Vec<LawCheck>;
}

struct Entry {
    spec: fn() -> SceneSpec,
    open: fn(&Params, f64) -> Box<dyn Scene>,
}

const SCENES: &[Entry] = &[
    Entry { spec: scenes::oscillator::spec, open: scenes::oscillator::open },
    Entry { spec: scenes::damped::spec, open: scenes::damped::open },
    Entry { spec: scenes::pendulum::spec, open: scenes::pendulum::open },
    Entry { spec: scenes::double_pendulum::spec, open: scenes::double_pendulum::open },
    Entry { spec: scenes::orbit::spec, open: scenes::orbit::open },
    Entry { spec: scenes::wave::spec, open: scenes::wave::open },
    Entry { spec: scenes::quantum_oscillator::spec, open: scenes::quantum_oscillator::open },
    Entry { spec: scenes::barrier::spec, open: scenes::barrier::open },
    Entry { spec: scenes::blackbody::spec, open: scenes::blackbody::open },
    Entry { spec: scenes::ideal_gas::spec, open: scenes::ideal_gas::open },
    Entry { spec: scenes::twins::spec, open: scenes::twins::open },
    Entry { spec: scenes::tight_binding::spec, open: scenes::tight_binding::open },
];

/// The built-in scenes, in teaching order.
pub fn catalog() -> Vec<SceneSpec> {
    SCENES.iter().map(|e| (e.spec)()).collect()
}

/// Opens a built-in scene. Parameters are sanitized, so any map is accepted.
pub fn open(id: &str, params: &Params) -> Option<(SceneSpec, Box<dyn Scene>)> {
    SCENES.iter().find_map(|e| {
        let spec = (e.spec)();
        (spec.id == id).then(|| {
            let scene = (e.open)(&spec.sanitize(params), spec.duration);
            (spec, scene)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gp_scene::Prim;

    #[test]
    fn specs_are_valid_and_unique() {
        let specs = catalog();
        for (i, s) in specs.iter().enumerate() {
            s.validate().unwrap();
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
    fn frames_are_pure() {
        for spec in catalog() {
            let (_, s) = open(&spec.id, &spec.defaults()).unwrap();
            let a = s.frame(1.0);
            s.frame(3.0);
            assert_eq!(a, s.frame(1.0), "{}", spec.id);
        }
    }
}
