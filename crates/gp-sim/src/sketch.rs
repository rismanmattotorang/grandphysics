//! Small constructors that keep the scene files readable.

use gp_scene::{
    Chart, Domain, Ink, LawCheck, LeanRef, Panel, ParamSpec, Point, Prim, Readout, Role, SCENE_SCHEMA, SceneSpec,
    Series,
};

pub fn line(pts: Vec<Point>, ink: Ink, w: f64) -> Prim {
    Prim::Line { pts, ink, w, dash: false }
}

pub fn dashed(pts: Vec<Point>, ink: Ink, w: f64) -> Prim {
    Prim::Line { pts, ink, w, dash: true }
}

pub fn disc(c: Point, r: f64, ink: Ink) -> Prim {
    Prim::Disc { c, r, ink }
}

pub fn arrow(from: Point, to: Point, ink: Ink) -> Prim {
    Prim::Arrow { from, to, ink, w: 2.0 }
}

pub fn label(at: Point, text: impl Into<String>, ink: Ink) -> Prim {
    Prim::Label { at, text: text.into(), ink }
}

/// A closed region between a curve and a horizontal baseline.
pub fn area(mut curve: Vec<Point>, base: f64, ink: Ink, alpha: f64) -> Prim {
    if let (Some(&[x0, _]), Some(&[x1, _])) = (curve.first(), curve.last()) {
        curve.push([x1, base]);
        curve.push([x0, base]);
    }
    Prim::Area { pts: curve, ink, alpha }
}

/// A scalar field sampled at the centres of `n × n` cells. Values beyond
/// `±1` saturate.
pub fn field(rect: [f64; 4], n: usize, inks: [Ink; 2], f: impl Fn(Point) -> f64) -> Prim {
    let cell = |i: usize, lo: f64, hi: f64| lo + (hi - lo) * (i as f64 + 0.5) / n as f64;
    let v = (0..n * n)
        .map(|k| f([cell(k % n, rect[0], rect[2]), cell(k / n, rect[1], rect[3])]))
        .map(|x| (x.clamp(-1.0, 1.0) * 100.0).round() as i8)
        .collect();
    Prim::Field { rect, nx: n, v, inks }
}

/// Deterministic random numbers (splitmix64), so that every run is the same.
pub struct Rng(pub u64);

impl Rng {
    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Normal with mean 0 and variance 1.
    pub fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.unit()).ln()).sqrt() * (std::f64::consts::TAU * self.unit()).cos()
    }
}

/// An oblique view of three-dimensional points: `z` is up, and the camera looks
/// down by `tilt` after a turn of `yaw` around the vertical.
pub fn project(p: [f64; 3], yaw: f64, tilt: f64) -> Point {
    let (s, c) = yaw.sin_cos();
    let (x, y) = (c * p[0] - s * p[1], s * p[0] + c * p[1]);
    let (st, ct) = tilt.sin_cos();
    [x, ct * p[2] + st * y]
}

/// A zig-zag spring between two points.
pub fn spring(from: Point, to: Point, coils: usize, amp: f64, ink: Ink) -> Prim {
    let d = [to[0] - from[0], to[1] - from[1]];
    let len = d[0].hypot(d[1]).max(1e-9);
    let normal = [-d[1] / len, d[0] / len];
    let n = coils * 2;
    let mut pts = vec![from];
    for i in 0..=n {
        let u = 0.1 + 0.8 * i as f64 / n as f64;
        let side = if i == 0 || i == n {
            0.0
        } else if i % 2 == 0 {
            amp
        } else {
            -amp
        };
        pts.push([from[0] + u * d[0] + side * normal[0], from[1] + u * d[1] + side * normal[1]]);
    }
    pts.push(to);
    line(pts, ink, 2.0)
}

pub fn circle(c: Point, r: f64) -> Vec<Point> {
    (0..=96)
        .map(|i| {
            let a = f64::from(i) / 96.0 * std::f64::consts::TAU;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

pub fn curve(x0: f64, x1: f64, n: usize, f: impl Fn(f64) -> f64) -> Vec<Point> {
    (0..=n)
        .map(|i| {
            let x = x0 + (x1 - x0) * i as f64 / n as f64;
            [x, f(x)]
        })
        .collect()
}

pub fn stage(title: &str, view: [f64; 4], prims: Vec<Prim>) -> Panel {
    Panel { title: title.into(), view, equal: true, axes: None, prims }
}

pub fn graph(title: &str, view: [f64; 4], axes: [&str; 2], prims: Vec<Prim>) -> Panel {
    Panel { title: title.into(), view, equal: false, axes: Some(axes.map(Into::into)), prims }
}

/// Scenes use units of order one, so anything below `1e-12` is rounding noise.
pub fn readout(label: &str, value: f64, unit: &str) -> Readout {
    let value = if value.abs() < 1e-12 { 0.0 } else { value };
    Readout { label: label.into(), value, unit: unit.into() }
}

pub fn series(label: &str, ink: Ink, pts: Vec<Point>) -> Series {
    Series { label: label.into(), ink, pts }
}

pub fn timeline(title: &str, y: &str, series: Vec<Series>) -> Chart {
    Chart { title: title.into(), x: "time (s)".into(), y: y.into(), series, timeline: true }
}

pub fn chart(title: &str, x: &str, y: &str, series: Vec<Series>) -> Chart {
    Chart { title: title.into(), x: x.into(), y: y.into(), series, timeline: false }
}

pub fn proved(law: &str, lean: &str, residual: f64, tolerance: f64) -> LawCheck {
    LawCheck { law: law.into(), lean: Some(lean.into()), residual, tolerance }
}

pub fn standard(law: &str, residual: f64, tolerance: f64) -> LawCheck {
    LawCheck { law: law.into(), lean: None, residual, tolerance }
}

pub fn param(id: &str, symbol: &str, label: &str, unit: &str, range: [f64; 3], default: f64) -> ParamSpec {
    ParamSpec {
        id: id.into(),
        symbol: symbol.into(),
        label: label.into(),
        unit: unit.into(),
        min: range[0],
        max: range[1],
        step: range[2],
        default,
        options: vec![],
    }
}

pub fn choice(id: &str, label: &str, options: &[&str]) -> ParamSpec {
    ParamSpec {
        options: options.iter().map(|s| s.to_string()).collect(),
        ..param(id, "", label, "", [0.0, options.len() as f64 - 1.0, 1.0], 0.0)
    }
}

pub fn defines(name: &str, note: &str) -> LeanRef {
    LeanRef { name: name.into(), role: Role::Defines, note: note.into() }
}

pub fn checks(name: &str, note: &str) -> LeanRef {
    LeanRef { name: name.into(), role: Role::Checks, note: note.into() }
}

pub struct About<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub domain: Domain,
    pub idea: &'a str,
    pub explore: &'a [&'a str],
    pub equation: &'a str,
    pub duration: f64,
}

pub fn spec(a: About, params: Vec<ParamSpec>, lean: Vec<LeanRef>) -> SceneSpec {
    SceneSpec {
        schema: SCENE_SCHEMA.into(),
        id: a.id.into(),
        title: a.title.into(),
        domain: a.domain,
        idea: a.idea.into(),
        explore: a.explore.iter().map(|s| s.to_string()).collect(),
        equation: a.equation.into(),
        duration: a.duration,
        params,
        lean,
        challenge: None,
    }
}

/// Gives both axes of a graph the same scale.
pub trait Square {
    fn square(self) -> Self;
}

impl Square for Panel {
    fn square(mut self) -> Self {
        self.equal = true;
        self
    }
}
