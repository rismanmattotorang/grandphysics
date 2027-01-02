//! User and AI authored scenes as data.
//!
//! A `.gpscene.json` file states variables, their rates of change, and shapes
//! whose coordinates are formulas. The formula language has no loops, calls to
//! user code, or I/O, so evaluating any accepted file terminates and touches
//! nothing outside it. That is what makes AI-written scenes safe to open.

use crate::integrate::{Track, rk4};
use crate::{Scene, sketch};
use gp_scene::{
    Chart, Frame, Ink, LawCheck, LeanRef, Panel, ParamSpec, Params, Prim, Readout, SCENE_SCHEMA, SceneSpec, Series,
};
use serde::{Deserialize, Serialize};

const MAX_STATE: usize = 12;
const MAX_DEPTH: usize = 48;
const MAX_FORMULA: usize = 2000;
const MAX_SHAPES: usize = 200;
/// Trails replay history, so they dominate the cost of a frame.
const MAX_TRAILS: usize = 8;
const MAX_FILE: usize = 64 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneFile {
    pub schema: String,
    pub id: String,
    pub title: String,
    pub domain: gp_scene::Domain,
    pub idea: String,
    #[serde(default)]
    pub explore: Vec<String>,
    #[serde(default)]
    pub equation: String,
    pub duration: f64,
    #[serde(default)]
    pub params: Vec<ParamSpec>,
    #[serde(default)]
    pub lean: Vec<LeanRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<gp_scene::Challenge>,
    /// State variables in order, each with an initial value and a rate.
    #[serde(default)]
    pub state: Vec<StateVar>,
    /// Named intermediate formulas, usable by later ones, shapes and charts.
    #[serde(default)]
    pub define: Vec<Definition>,
    /// `[x_min, y_min, x_max, y_max]`.
    pub view: [f64; 4],
    pub shapes: Vec<Shape>,
    #[serde(default)]
    pub readouts: Vec<Definition>,
    /// Formulas that must stay constant; each becomes a law check.
    #[serde(default)]
    pub conserved: Vec<Conserved>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateVar {
    pub id: String,
    pub init: String,
    pub rate: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id: String,
    pub value: String,
    #[serde(default)]
    pub unit: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conserved {
    pub law: String,
    pub value: String,
    #[serde(default)]
    pub lean: Option<String>,
    pub tolerance: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    Line {
        from: [String; 2],
        to: [String; 2],
        ink: Ink,
    },
    Arrow {
        from: [String; 2],
        to: [String; 2],
        ink: Ink,
    },
    Spring {
        from: [String; 2],
        to: [String; 2],
        ink: Ink,
    },
    Disc {
        at: [String; 2],
        r: f64,
        ink: Ink,
    },
    Circle {
        at: [String; 2],
        radius: String,
        ink: Ink,
    },
    Label {
        at: [String; 2],
        text: String,
        ink: Ink,
    },
    /// `y` as a formula in `x`, drawn across the view.
    Curve {
        y: String,
        ink: Ink,
    },
    /// The path of a moving point since the start.
    Trail {
        at: [String; 2],
        ink: Ink,
    },
}

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Var(usize),
    Neg(Box<Expr>),
    Bin(u8, Box<Expr>, Box<Expr>),
    Call(Func, Vec<Expr>),
}

#[derive(Clone, Copy, Debug)]
enum Func {
    One(fn(f64) -> f64),
    Two(fn(f64, f64) -> f64),
}

/// Names accepted in formulas, for prompts and documentation.
pub const FUNCTIONS: &str = "sin cos tan asin acos atan sinh cosh tanh exp ln log10 sqrt abs sign floor step min max atan2 hypot mod, and the constant pi";

fn function(name: &str) -> Option<Func> {
    Some(match name {
        "sin" => Func::One(f64::sin),
        "cos" => Func::One(f64::cos),
        "tan" => Func::One(f64::tan),
        "asin" => Func::One(f64::asin),
        "acos" => Func::One(f64::acos),
        "atan" => Func::One(f64::atan),
        "sinh" => Func::One(f64::sinh),
        "cosh" => Func::One(f64::cosh),
        "tanh" => Func::One(f64::tanh),
        "exp" => Func::One(f64::exp),
        "ln" => Func::One(f64::ln),
        "log10" => Func::One(f64::log10),
        "sqrt" => Func::One(f64::sqrt),
        "abs" => Func::One(f64::abs),
        "sign" => Func::One(f64::signum),
        "floor" => Func::One(f64::floor),
        "step" => Func::One(|x| if x >= 0.0 { 1.0 } else { 0.0 }),
        "min" => Func::Two(f64::min),
        "max" => Func::Two(f64::max),
        "atan2" => Func::Two(f64::atan2),
        "hypot" => Func::Two(f64::hypot),
        "mod" => Func::Two(f64::rem_euclid),
        _ => return None,
    })
}

impl Expr {
    fn eval(&self, env: &[f64]) -> f64 {
        match self {
            Expr::Num(v) => *v,
            Expr::Var(i) => env[*i],
            Expr::Neg(e) => -e.eval(env),
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(env), b.eval(env));
                match op {
                    b'+' => a + b,
                    b'-' => a - b,
                    b'*' => a * b,
                    b'/' => a / b,
                    _ => a.powf(b),
                }
            }
            Expr::Call(Func::One(f), a) => f(a[0].eval(env)),
            Expr::Call(Func::Two(f), a) => f(a[0].eval(env), a[1].eval(env)),
        }
    }
}

/// The value of one formula.
pub(crate) fn value(formula: &str, names: &[String], values: &[f64]) -> Result<f64, String> {
    parse(formula, names).map(|e| e.eval(values))
}

struct Parser<'a> {
    src: &'a [u8],
    at: usize,
    names: &'a [String],
    depth: usize,
}

fn parse(src: &str, names: &[String]) -> Result<Expr, String> {
    if src.len() > MAX_FORMULA {
        return Err(format!("formula is longer than {MAX_FORMULA} characters"));
    }
    let mut p = Parser { src: src.as_bytes(), at: 0, names, depth: 0 };
    let e = p.sum()?;
    p.space();
    if p.at < p.src.len() { Err(format!("unexpected text at column {} of {src:?}", p.at + 1)) } else { Ok(e) }
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.src.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }
    fn eat(&mut self, options: &[u8]) -> Option<u8> {
        self.space();
        let c = *self.src.get(self.at)?;
        options.contains(&c).then(|| {
            self.at += 1;
            c
        })
    }
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("formula is nested too deeply".into());
        }
        let out = f(self);
        self.depth -= 1;
        out
    }
    fn sum(&mut self) -> Result<Expr, String> {
        let mut a = self.product()?;
        while let Some(op) = self.eat(b"+-") {
            a = Expr::Bin(op, a.into(), self.product()?.into());
        }
        Ok(a)
    }
    fn product(&mut self) -> Result<Expr, String> {
        let mut a = self.unary()?;
        while let Some(op) = self.eat(b"*/") {
            a = Expr::Bin(op, a.into(), self.unary()?.into());
        }
        Ok(a)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat(b"-").is_some() {
            return Ok(Expr::Neg(self.nested(Self::unary)?.into()));
        }
        let base = self.atom()?;
        // Right associative, and binds tighter than a leading minus.
        if self.eat(b"^").is_some() {
            return Ok(Expr::Bin(b'^', base.into(), self.nested(Self::unary)?.into()));
        }
        Ok(base)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        self.space();
        let rest = &self.src[self.at..];
        let Some(&c) = rest.first() else { return Err("formula ends too early".into()) };
        if c == b'(' {
            self.at += 1;
            let e = self.nested(Self::sum)?;
            return self.eat(b")").map(|_| e).ok_or_else(|| "missing ')'".into());
        }
        if c.is_ascii_digit() || c == b'.' {
            let mut n = 0;
            while n < rest.len() {
                let exponent_sign = matches!(rest[n], b'+' | b'-') && matches!(rest[n - 1], b'e' | b'E');
                if rest[n].is_ascii_digit()
                    || rest[n] == b'.'
                    || (matches!(rest[n], b'e' | b'E') && n > 0)
                    || (n > 0 && exponent_sign)
                {
                    n += 1;
                } else {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&rest[..n]);
            self.at += n;
            return text.parse().map(Expr::Num).map_err(|_| format!("bad number {text:?}"));
        }
        let n = rest.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
        if n == 0 {
            return Err(format!("unexpected character at column {}", self.at + 1));
        }
        let word = String::from_utf8_lossy(&rest[..n]).into_owned();
        self.at += n;
        if let Some(f) = function(&word) {
            self.eat(b"(").ok_or(format!("{word} needs parentheses"))?;
            let mut args = vec![self.nested(Self::sum)?];
            if matches!(f, Func::Two(_)) {
                self.eat(b",").ok_or(format!("{word} takes two arguments"))?;
                args.push(self.nested(Self::sum)?);
            }
            return self.eat(b")").map(|_| Expr::Call(f, args)).ok_or("missing ')'".into());
        }
        if word == "pi" {
            return Ok(Expr::Num(std::f64::consts::PI));
        }
        self.names.iter().position(|v| *v == word).map(Expr::Var).ok_or(format!("unknown name {word:?}"))
    }
}

enum Drawn {
    Line([Expr; 4], Ink),
    Arrow([Expr; 4], Ink),
    Spring([Expr; 4], Ink),
    Disc([Expr; 2], f64, Ink),
    Circle([Expr; 2], Expr, Ink),
    Label([Expr; 2], String, Ink),
    Curve(Expr, Ink),
    Trail([Expr; 2], Ink),
}

struct Custom {
    file: SceneFile,
    /// Environment layout: parameters, `t`, state, definitions, then `x`.
    base: Vec<f64>,
    defs: Vec<Expr>,
    shapes: Vec<Drawn>,
    readouts: Vec<Expr>,
    conserved: Vec<Expr>,
    track: Option<Track<MAX_STATE>>,
}

pub fn parse_file(json: &str) -> Result<SceneFile, String> {
    if json.len() > MAX_FILE {
        return Err(format!("scene files are limited to {} KB", MAX_FILE / 1024));
    }
    let file: SceneFile = serde_json::from_str(json).map_err(|e| e.to_string())?;
    spec_of(&file).validate().map_err(|e| e.to_string())?;
    Ok(file)
}

pub fn spec_of(f: &SceneFile) -> SceneSpec {
    SceneSpec {
        schema: f.schema.clone(),
        id: f.id.clone(),
        title: f.title.clone(),
        domain: f.domain,
        idea: f.idea.clone(),
        explore: f.explore.clone(),
        equation: f.equation.clone(),
        duration: f.duration,
        params: f.params.clone(),
        lean: f.lean.clone(),
        challenge: f.challenge.clone(),
    }
}

/// Parses, checks and simulates a scene file.
pub fn open(json: &str, params: &Params) -> Result<(SceneSpec, Box<dyn Scene>), String> {
    let file = parse_file(json)?;
    let spec = spec_of(&file);
    if file.state.len() > MAX_STATE || file.shapes.len() > MAX_SHAPES || file.define.len() > MAX_SHAPES {
        return Err(format!("at most {MAX_STATE} state variables and {MAX_SHAPES} shapes or definitions"));
    }
    if file.shapes.iter().filter(|s| matches!(s, Shape::Trail { .. })).count() > MAX_TRAILS {
        return Err(format!("at most {MAX_TRAILS} trails"));
    }
    let [x0, y0, x1, y1] = file.view;
    if !(file.view.iter().all(|v| v.is_finite()) && x0 < x1 && y0 < y1) {
        return Err("view must be [x_min, y_min, x_max, y_max]".into());
    }
    let values = spec.sanitize(params);
    let mut names: Vec<String> = file.params.iter().map(|p| p.id.clone()).collect();
    let mut base: Vec<f64> = names.iter().map(|n| values[n]).collect();
    let mut declare = |names: &mut Vec<String>, id: &str| -> Result<(), String> {
        let ok = id.starts_with(|c: char| c.is_ascii_alphabetic())
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ok || function(id).is_some() || id == "pi" || id == "x" || names.iter().any(|n| n == id) {
            return Err(format!("{id:?} cannot be used as a name here"));
        }
        names.push(id.into());
        base.push(0.0);
        Ok(())
    };
    let n_params = names.len();
    let init = file.state.iter().map(|s| parse(&s.init, &names[..n_params])).collect::<Result<Vec<_>, _>>()?;
    declare(&mut names, "t")?;
    for s in &file.state {
        declare(&mut names, &s.id)?;
    }
    let mut defs = Vec::new();
    for d in &file.define {
        defs.push(parse(&d.value, &names).map_err(|e| format!("{}: {e}", d.id))?);
        declare(&mut names, &d.id)?;
    }
    let rates = file
        .state
        .iter()
        .map(|s| parse(&s.rate, &names).map_err(|e| format!("rate of {}: {e}", s.id)))
        .collect::<Result<Vec<_>, _>>()?;
    let plain = names.clone();
    names.push("x".into());
    base.push(0.0);
    let pair = |a: &[String; 2]| -> Result<[Expr; 2], String> { Ok([parse(&a[0], &plain)?, parse(&a[1], &plain)?]) };
    let quad = |a: &[String; 2], b: &[String; 2]| -> Result<[Expr; 4], String> {
        let ([p, q], [r, s]) = (pair(a)?, pair(b)?);
        Ok([p, q, r, s])
    };
    let shapes = file
        .shapes
        .iter()
        .enumerate()
        .map(|(i, s)| {
            Ok(match s {
                Shape::Line { from, to, ink } => Drawn::Line(quad(from, to)?, *ink),
                Shape::Arrow { from, to, ink } => Drawn::Arrow(quad(from, to)?, *ink),
                Shape::Spring { from, to, ink } => Drawn::Spring(quad(from, to)?, *ink),
                Shape::Disc { at, r, ink } => Drawn::Disc(pair(at)?, r.clamp(0.5, 200.0), *ink),
                Shape::Circle { at, radius, ink } => Drawn::Circle(pair(at)?, parse(radius, &plain)?, *ink),
                Shape::Label { at, text, ink } => Drawn::Label(pair(at)?, text.clone(), *ink),
                Shape::Curve { y, ink } => Drawn::Curve(parse(y, &names)?, *ink),
                Shape::Trail { at, ink } => Drawn::Trail(pair(at)?, *ink),
            })
            .map_err(|e: String| format!("shape {}: {e}", i + 1))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let list = |v: Vec<&String>| v.into_iter().map(|s| parse(s, &plain)).collect::<Result<Vec<_>, _>>();
    let readouts = list(file.readouts.iter().map(|d| &d.value).collect())?;
    let conserved = list(file.conserved.iter().map(|c| &c.value).collect())?;

    let mut scene = Custom { base, defs, shapes, readouts, conserved, track: None, file };
    if !scene.file.state.is_empty() {
        let mut x0 = [0.0; MAX_STATE];
        for (slot, e) in x0.iter_mut().zip(&init) {
            *slot = e.eval(&scene.base);
        }
        let n = scene.file.state.len();
        let dt = scene.file.duration / (scene.file.duration / 0.002).ceil().min(30_000.0);
        let track = rk4(x0, dt, scene.file.duration - dt * 1e-6, |t, s| {
            let env = scene.env(t, Some(s));
            let mut out = [0.0; MAX_STATE];
            for (slot, r) in out[..n].iter_mut().zip(&rates) {
                *slot = r.eval(&env);
            }
            out
        });
        if let Some(i) = track.states.iter().position(|s| s.iter().any(|v| !v.is_finite())) {
            return Err(format!("the simulation leaves finite numbers at t = {:.3}", i as f64 * dt));
        }
        scene.track = Some(track);
    }
    for k in 0..=8 {
        let f = scene.frame(scene.file.duration * f64::from(k) / 8.0);
        if f.readouts.iter().any(|r| !r.value.is_finite()) {
            return Err("a readout is not a finite number".into());
        }
    }
    Ok((spec, Box::new(scene)))
}

impl Custom {
    fn env(&self, t: f64, state: Option<&[f64; MAX_STATE]>) -> Vec<f64> {
        let mut env = self.base.clone();
        let p = self.file.params.len();
        env[p] = t;
        let n = self.file.state.len();
        if let Some(s) = state {
            env[p + 1..p + 1 + n].copy_from_slice(&s[..n]);
        }
        for (i, d) in self.defs.iter().enumerate() {
            env[p + 1 + n + i] = d.eval(&env);
        }
        env
    }
    fn env_at(&self, t: f64) -> Vec<f64> {
        self.env(t, self.track.as_ref().map(|k| k.at(t)).as_ref())
    }
}

/// Keeps off-screen and undefined coordinates from reaching a renderer.
fn tame(v: f64) -> f64 {
    if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 }
}

impl Scene for Custom {
    fn frame(&self, t: f64) -> Frame {
        let env = self.env_at(t);
        let ev = |e: &Expr| tame(e.eval(&env));
        let [x0, y0, x1, y1] = self.file.view;
        let prims = self
            .shapes
            .iter()
            .map(|s| match s {
                Drawn::Line([a, b, c, d], ink) => sketch::line(vec![[ev(a), ev(b)], [ev(c), ev(d)]], *ink, 2.0),
                Drawn::Arrow([a, b, c, d], ink) => sketch::arrow([ev(a), ev(b)], [ev(c), ev(d)], *ink),
                Drawn::Spring([a, b, c, d], ink) => {
                    sketch::spring([ev(a), ev(b)], [ev(c), ev(d)], 11, 0.03 * (y1 - y0), *ink)
                }
                Drawn::Disc([a, b], r, ink) => sketch::disc([ev(a), ev(b)], *r, *ink),
                Drawn::Circle([a, b], r, ink) => sketch::line(sketch::circle([ev(a), ev(b)], ev(r)), *ink, 1.5),
                Drawn::Label([a, b], text, ink) => sketch::label([ev(a), ev(b)], text.clone(), *ink),
                Drawn::Curve(y, ink) => {
                    let mut e = env.clone();
                    let last = e.len() - 1;
                    let pts = (0..=240)
                        .map(|i| {
                            let x = x0 + (x1 - x0) * f64::from(i) / 240.0;
                            e[last] = x;
                            [x, tame(y.eval(&e))]
                        })
                        .collect();
                    sketch::line(pts, *ink, 2.5)
                }
                Drawn::Trail([a, b], ink) => {
                    let n = 240;
                    let pts = (0..=n)
                        .map(|i| self.env_at(t * f64::from(i) / f64::from(n)))
                        .map(|e| [tame(a.eval(&e)), tame(b.eval(&e))])
                        .collect();
                    sketch::line(pts, *ink, 1.5)
                }
            })
            .collect::<Vec<Prim>>();
        Frame {
            t,
            panels: vec![Panel {
                title: self.file.title.clone(),
                view: self.file.view,
                equal: true,
                axes: None,
                prims,
            }],
            readouts: self
                .file
                .readouts
                .iter()
                .zip(&self.readouts)
                .map(|(d, e)| Readout { label: d.id.replace('_', " "), value: e.eval(&env), unit: d.unit.clone() })
                .collect(),
            cloud: vec![],
        }
    }

    fn charts(&self) -> Vec<Chart> {
        let inks = [Ink::Primary, Ink::Secondary, Ink::Warm, Ink::Tertiary];
        let n = self.file.params.len() + 1;
        let times: Vec<f64> = (0..=200).map(|i| f64::from(i) / 200.0 * self.file.duration).collect();
        let envs: Vec<_> = times.iter().map(|t| self.env_at(*t)).collect();
        let series: Vec<Series> = self
            .file
            .state
            .iter()
            .enumerate()
            .take(inks.len())
            .map(|(i, s)| {
                sketch::series(&s.id, inks[i], times.iter().zip(&envs).map(|(t, e)| [*t, e[n + i]]).collect())
            })
            .collect();
        if series.is_empty() { vec![] } else { vec![sketch::timeline("State over time", "value", series)] }
    }

    fn checks(&self) -> Vec<LawCheck> {
        self.file
            .conserved
            .iter()
            .zip(&self.conserved)
            .map(|(c, e)| {
                let first = e.eval(&self.env_at(0.0));
                let worst = (0..=500)
                    .map(|i| e.eval(&self.env_at(self.file.duration * f64::from(i) / 500.0)))
                    .map(|v| (v - first).abs() / first.abs().max(1e-9))
                    .fold(0.0, |m: f64, v| if v.is_finite() { m.max(v) } else { f64::MAX });
                LawCheck { law: c.law.clone(), lean: c.lean.clone(), residual: worst, tolerance: c.tolerance }
            })
            .collect()
    }
}

/// A working file, used as the template for new scenes and in AI prompts.
pub const EXAMPLE: &str = include_str!("../../../examples/spring-pendulum.gpscene.json");

pub const SCHEMA_ID: &str = SCENE_SCHEMA;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_functions_exist() {
        let names = FUNCTIONS.split(',').next().unwrap();
        assert!(names.split(' ').all(|n| function(n).is_some()));
    }

    fn calc(s: &str) -> Result<f64, String> {
        parse(s, &["a".to_string()]).map(|e| e.eval(&[3.0]))
    }

    #[test]
    fn arithmetic_follows_the_usual_rules() {
        for (s, v) in [
            ("1 + 2 * a", 7.0),
            ("-a^2", -9.0),
            ("2^3^2", 512.0),
            ("2^-1", 0.5),
            ("8/2/2", 2.0),
            ("max(1, a) - mod(-1, 4)", 0.0),
            ("1.5e-1 * 2e1", 3.0),
            ("sin(pi/2)", 1.0),
        ] {
            assert!((calc(s).unwrap() - v).abs() < 1e-12, "{s}");
        }
    }

    #[test]
    fn bad_formulas_are_errors_not_panics() {
        let deep = "(".repeat(5000);
        let minus = "-".repeat(1500);
        for s in ["", "1 +", "sin a", "max(1)", "b", "1..2", "e+1", "a a", "1e", "é", deep.as_str(), minus.as_str()] {
            assert!(calc(s).is_err(), "{s:.20}");
        }
    }

    #[test]
    fn example_runs_and_conserves_energy() {
        let (spec, scene) = open(EXAMPLE, &Params::new()).unwrap();
        assert!(scene.checks().iter().all(LawCheck::holds), "{:?}", scene.checks());
        assert_eq!(scene.frame(1.0), scene.frame(1.0));
        assert!(spec.params.len() > 1);
    }

    #[test]
    fn time_dependent_rates_integrate_correctly() {
        let json = EXAMPLE.replace("\"rate\": \"vx\"", "\"rate\": \"3*t^2\"");
        let (_, scene) = open(&json, &Params::new()).unwrap();
        let end = scene.charts()[0].series[0].pts.last().copied().unwrap();
        let start = scene.charts()[0].series[0].pts[0];
        assert!((end[1] - start[1] - end[0].powi(3)).abs() < 1e-3, "{start:?} {end:?}");
    }

    #[test]
    fn broken_files_are_rejected() {
        for (from, to) in [
            ("grandphysics.scene/1", "v9"),
            ("\"duration\": 20", "\"duration\": 1e9"),
            ("\"id\": \"vx\"", "\"id\": \"sin\""),
            ("\"title\"", "\"shell\": \"rm\", \"title\""),
        ] {
            assert!(EXAMPLE.contains(from));
            assert!(open(&EXAMPLE.replacen(from, to, 1), &Params::new()).is_err(), "{to}");
        }
    }
}
