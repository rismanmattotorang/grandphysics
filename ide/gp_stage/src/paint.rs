//! Draws scene panels with GPUI paths. Everything is vector geometry, so the
//! stage is sharp at every scale factor.

use gp_scene::{Chart, Ink, Panel, Prim};
use gpui::{
    App, Bounds, ContentMask, Hsla, PathBuilder, Pixels, Point, SharedString, TextAlign, TextRun, Window, fill, point,
    px, quad, rgb, size, transparent_black,
};
use theme::ActiveTheme;

pub struct Palette {
    light: bool,
    pub text: Hsla,
    muted: Hsla,
    faint: Hsla,
    /// Draws the kept run: everything in one quiet grey.
    ghost: bool,
}

impl Palette {
    pub fn new(cx: &App) -> Self {
        let colors = cx.theme().colors();
        Self {
            light: cx.theme().appearance().is_light(),
            text: colors.text,
            muted: colors.text_muted,
            faint: colors.border,
            ghost: false,
        }
    }

    fn ghost(&self) -> Self {
        Self { ghost: true, ..*self }
    }

    /// The four data inks are separable under the common colour-vision
    /// deficiencies and keep 3:1 contrast on both surfaces.
    pub fn ink(&self, ink: Ink) -> Hsla {
        if self.ghost {
            return self.muted.opacity(0.45);
        }
        let pick = |light, dark| rgb(if self.light { light } else { dark }).into();
        match ink {
            Ink::Primary => pick(0x2456e6, 0x5b8cff),
            Ink::Secondary => pick(0xcf7b00, 0xd48a18),
            Ink::Tertiary => pick(0x00a389, 0x1db39a),
            Ink::Warm => pick(0xb23a8e, 0xbf4a9a),
            Ink::Muted => self.muted,
            Ink::Faint => self.faint,
            Ink::Text => self.text,
        }
    }
}

const SMALL: f32 = 11.0;
const LABEL: f32 = 12.0;

fn text(window: &mut Window, cx: &mut App, s: &str, size: f32, color: Hsla, at: Point<Pixels>, anchor: (f32, f32)) {
    if s.is_empty() {
        return;
    }
    let s: SharedString = s.replace('\n', " ").into();
    let run = TextRun {
        len: s.len(),
        font: window.text_style().font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(s, px(size), &[run], None);
    let height = px(size * 1.3);
    let origin = point(at.x - line.width() * anchor.0, at.y - height * anchor.1);
    line.paint(origin, height, TextAlign::Left, None, window, cx).ok();
}

fn polyline(window: &mut Window, pts: &[Point<Pixels>], width: f32, dash: bool, color: Hsla) {
    let Some((first, rest)) = pts.split_first() else { return };
    let mut path = PathBuilder::stroke(px(width));
    if dash {
        path = path.dash_array(&[px(5.), px(4.)]);
    }
    path.move_to(*first);
    for p in rest {
        path.line_to(*p);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn polygon(window: &mut Window, pts: &[Point<Pixels>], color: Hsla) {
    if pts.len() < 3 {
        return;
    }
    let mut path = PathBuilder::fill();
    path.add_polygon(pts, true);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn disc(window: &mut Window, c: Point<Pixels>, r: f32, color: Hsla) {
    let bounds = Bounds::new(point(c.x - px(r), c.y - px(r)), size(px(2. * r), px(2. * r)));
    window.paint_quad(quad(bounds, px(r), color, px(0.), transparent_black(), Default::default()));
}

/// Round tick positions, at most `n + 1` of them.
pub fn ticks(lo: f64, hi: f64, n: f64) -> Vec<f64> {
    let span = hi - lo;
    if !(span.is_finite() && span > 0.0) {
        return vec![];
    }
    let raw = span / n;
    let unit = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * unit).find(|s| *s >= raw * 0.999).unwrap_or(raw);
    let first = (lo / step).ceil() as i64;
    (first..).map(|k| k as f64 * step).take_while(|v| *v <= hi + step * 1e-9).collect()
}

pub fn number(v: f64) -> String {
    let a = v.abs();
    if v == 0.0 {
        "0".into()
    } else if !(1e-3..1e5).contains(&a) {
        format!("{v:.2e}")
    } else {
        let digits = (3 - a.log10().floor() as i32).clamp(0, 4) as usize;
        let s = format!("{v:.digits$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s }
    }
}

/// World to screen transform for a panel drawn in `area`.
struct Map {
    area: Bounds<Pixels>,
    view: [f64; 4],
}

impl Map {
    fn new(area: Bounds<Pixels>, mut view: [f64; 4], equal: bool) -> Self {
        let (w, h) = (f64::from(f32::from(area.size.width)), f64::from(f32::from(area.size.height)));
        if equal && w > 0.0 && h > 0.0 {
            // Widen the looser axis so that one unit has one length.
            let (vw, vh) = (view[2] - view[0], view[3] - view[1]);
            let scale = (vw / w).max(vh / h);
            let (dx, dy) = ((scale * w - vw) / 2.0, (scale * h - vh) / 2.0);
            view = [view[0] - dx, view[1] - dy, view[2] + dx, view[3] + dy];
        }
        Self { area, view }
    }

    fn at(&self, p: [f64; 2]) -> Point<Pixels> {
        let fx = (p[0] - self.view[0]) / (self.view[2] - self.view[0]);
        let fy = (p[1] - self.view[1]) / (self.view[3] - self.view[1]);
        // Far outside the clip region, exact position no longer matters.
        let (fx, fy) = (fx.clamp(-4.0, 5.0) as f32, fy.clamp(-4.0, 5.0) as f32);
        point(self.area.left() + self.area.size.width * fx, self.area.bottom() - self.area.size.height * fy)
    }

    fn all(&self, pts: &[[f64; 2]]) -> Vec<Point<Pixels>> {
        pts.iter().map(|p| self.at(*p)).collect()
    }
}

/// Draws a panel, with the same panel of a kept run behind it.
pub fn panel(
    p: &Panel,
    kept: Option<&Panel>,
    bounds: Bounds<Pixels>,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) {
    let (left, bottom) = if p.axes.is_some() { (46., 34.) } else { (6., 6.) };
    let top = if p.title.is_empty() { 8. } else { 26. };
    let area = Bounds::from_corners(
        point(bounds.left() + px(left), bounds.top() + px(top)),
        point(bounds.right() - px(10.), bounds.bottom() - px(bottom)),
    );
    if area.size.width < px(20.) || area.size.height < px(20.) {
        return;
    }
    let map = Map::new(area, p.view, p.equal);
    text(window, cx, &p.title, LABEL, palette.muted, point(bounds.left() + px(6.), bounds.top() + px(4.)), (0., 0.));
    if let Some([x, y]) = &p.axes {
        axes(&map, x, y, palette, window, cx);
    }
    window.with_content_mask(Some(ContentMask { bounds: area, ..Default::default() }), |window| {
        let behind = kept.iter().flat_map(|k| &k.prims);
        for prim in behind.filter(|p| !matches!(p, Prim::Field { .. } | Prim::Label { .. })) {
            draw(prim, &map, &palette.ghost(), window, cx);
        }
        for prim in &p.prims {
            draw(prim, &map, palette, window, cx);
        }
    });
}

fn axes(map: &Map, x: &str, y: &str, palette: &Palette, window: &mut Window, cx: &mut App) {
    let (area, v) = (map.area, map.view);
    let hair = |a, b| Bounds::new(a, b);
    for t in ticks(v[0], v[2], (f64::from(f32::from(area.size.width)) / 90.0).max(2.0)) {
        let at = map.at([t, v[1]]);
        window.paint_quad(fill(
            hair(point(at.x, area.top()), size(px(1.), area.size.height)),
            palette.faint.opacity(0.55),
        ));
        text(window, cx, &number(t), SMALL, palette.muted, point(at.x, area.bottom() + px(3.)), (0.5, 0.));
    }
    for t in ticks(v[1], v[3], (f64::from(f32::from(area.size.height)) / 48.0).max(2.0)) {
        let at = map.at([v[0], t]);
        window.paint_quad(fill(
            hair(point(area.left(), at.y), size(area.size.width, px(1.))),
            palette.faint.opacity(0.55),
        ));
        text(window, cx, &number(t), SMALL, palette.muted, point(area.left() - px(5.), at.y), (1., 0.5));
    }
    text(window, cx, x, SMALL, palette.muted, point(area.right(), area.bottom() + px(18.)), (1., 0.));
    // The vertical caption sits on the title row, upright and easy to read.
    text(window, cx, y, SMALL, palette.muted, point(area.right(), area.top() - px(19.)), (1., 0.));
}

fn draw(prim: &Prim, map: &Map, palette: &Palette, window: &mut Window, cx: &mut App) {
    match prim {
        Prim::Line { pts, ink, w, dash } => polyline(window, &map.all(pts), *w as f32, *dash, palette.ink(*ink)),
        Prim::Area { pts, ink, alpha } => polygon(window, &map.all(pts), palette.ink(*ink).opacity(*alpha as f32)),
        Prim::Disc { c, r, ink } => disc(window, map.at(*c), *r as f32, palette.ink(*ink)),
        Prim::Dots { pts, r, ink } => {
            for p in pts {
                disc(window, map.at(*p), *r as f32, palette.ink(*ink));
            }
        }
        Prim::Arrow { from, to, ink, w } => {
            let (a, b, color) = (map.at(*from), map.at(*to), palette.ink(*ink));
            let (dx, dy) = (f32::from(b.x - a.x), f32::from(b.y - a.y));
            let length = dx.hypot(dy);
            if length < 1.0 {
                return;
            }
            let (ux, uy) = (dx / length, dy / length);
            let head = (3.5 * *w as f32 + 3.0).min(length);
            let base = point(b.x - px(ux * head), b.y - px(uy * head));
            polyline(window, &[a, base], *w as f32, false, color);
            let side = head * 0.45;
            let (ox, oy) = (px(-uy * side), px(ux * side));
            polygon(window, &[b, point(base.x + ox, base.y + oy), point(base.x - ox, base.y - oy)], color);
        }
        Prim::Field { rect, nx, v, inks } => {
            let ny = v.len() / (*nx).max(1);
            let (lo, hi) = (map.at([rect[0], rect[1]]), map.at([rect[2], rect[3]]));
            // Whole-pixel edges, shared by neighbours, leave no seams.
            let x = |i: usize| (lo.x + (hi.x - lo.x) * (i as f32 / *nx as f32)).round();
            let y = |j: usize| (lo.y + (hi.y - lo.y) * (j as f32 / ny as f32)).round();
            let inks = inks.map(|i| palette.ink(i));
            for (j, row) in v.chunks_exact((*nx).max(1)).enumerate() {
                let mut i = 0;
                // Equal neighbours become one rectangle.
                for run in row.chunk_by(|a, b| a == b) {
                    let (from, value) = (i, run[0]);
                    i += run.len();
                    if value != 0 {
                        let color = inks[usize::from(value < 0)].opacity(f32::from(value).abs() / 100.0);
                        window
                            .paint_quad(fill(Bounds::from_corners(point(x(from), y(j + 1)), point(x(i), y(j))), color));
                    }
                }
            }
        }
        Prim::Label { at, text: s, ink } => text(window, cx, s, LABEL, palette.ink(*ink), map.at(*at), (0.5, 0.5)),
    }
}

/// A perspective view of the unit cube, turning slowly around the vertical.
pub fn cloud(pts: &[[f32; 3]], turn: f32, bounds: Bounds<Pixels>, palette: &Palette, window: &mut Window) {
    let scale = f32::from(bounds.size.width.min(bounds.size.height)) * 0.62;
    let (s, c) = (turn.sin(), turn.cos());
    let project = |p: [f32; 3]| {
        let [x, y, z] = p.map(|v| v - 0.5);
        let (x, z) = (c * x + s * z, c * z - s * x);
        let (y, z) = (0.94 * y - 0.34 * z, 0.94 * z + 0.34 * y);
        let depth = 2.4 / (2.4 + z);
        (point(bounds.center().x + px(x * scale * depth), bounds.center().y - px(y * scale * depth)), depth)
    };
    for a in 0..8u8 {
        for bit in [1u8, 2, 4] {
            if a & bit == 0 {
                let corner = |k: u8| project([f32::from(k & 1), f32::from((k >> 1) & 1), f32::from((k >> 2) & 1)]).0;
                polyline(window, &[corner(a), corner(a | bit)], 1.0, false, palette.faint);
            }
        }
    }
    let mut dots: Vec<_> = pts.iter().map(|p| project(*p)).collect();
    dots.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (at, depth) in dots {
        let near = ((depth - 0.75) / 0.7).clamp(0.25, 1.0);
        disc(window, at, 2.6 * depth, palette.ink(Ink::Primary).opacity(near));
    }
}

/// A chart becomes a panel, so scenes and charts share one renderer.
pub fn chart_panel(chart: &Chart, kept: Option<&Chart>, cursor: Option<f64>) -> Option<Panel> {
    let old = || kept.iter().flat_map(|c| &c.series);
    let pts = || chart.series.iter().chain(old()).flat_map(|s| &s.pts);
    pts().next()?;
    let fold = |k: usize| pts().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[k]), hi.max(p[k])));
    let ((x0, x1), (y0, y1)) = (fold(0), fold(1));
    let pad = if y1 - y0 > 1e-9 * y1.abs().max(1e-300) { 0.08 * (y1 - y0) } else { 0.1 * y1.abs().max(1.0) };
    let view = [x0, y0 - pad, x1, y1 + pad];
    let line = |s: &gp_scene::Series, w, dash| Prim::Line { pts: s.pts.clone(), ink: s.ink, w, dash };
    let mut prims: Vec<Prim> =
        old().map(|s| line(s, 1.3, true)).chain(chart.series.iter().map(|s| line(s, 2.0, false))).collect();
    if let Some(t) = cursor.filter(|_| chart.timeline) {
        prims.push(Prim::Line { pts: vec![[t, view[1]], [t, view[3]]], ink: Ink::Muted, w: 1.0, dash: false });
        for s in &chart.series {
            let k = s.pts.partition_point(|p| p[0] < t).min(s.pts.len().saturating_sub(1));
            if let Some(p) = s.pts.get(k) {
                prims.push(Prim::Disc { c: *p, r: 4.0, ink: s.ink });
            }
        }
    }
    Some(Panel {
        title: chart.title.clone(),
        view,
        equal: false,
        axes: Some([chart.x.clone(), chart.y.clone()]),
        prims,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_and_inside() {
        assert_eq!(ticks(0.0, 10.0, 5.0), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(ticks(-0.9, 0.9, 4.0), [-0.5, 0.0, 0.5]);
        assert!(ticks(1.0, 1.0, 4.0).is_empty() && ticks(0.0, f64::NAN, 4.0).is_empty());
    }

    #[test]
    fn numbers_are_short() {
        for (v, s) in
            [(0.0, "0"), (0.5, "0.5"), (12.3456, "12.35"), (1500.0, "1500"), (6.62e-34, "6.62e-34"), (-2.0, "-2")]
        {
            assert_eq!(number(v), s);
        }
    }
}
