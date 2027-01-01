import { useEffect, useRef } from "react";
import type { Panel, Point, Prim } from "./core";
import { number, ticks } from "./format";
import type { Theme } from "./theme";

type Map2 = (p: Point) => Point;

function draw(g: CanvasRenderingContext2D, prim: Prim, at: Map2, theme: Theme) {
  const ink = theme.inks[prim.ink];
  const trace = (pts: Point[]) => {
    g.beginPath();
    for (const p of pts) g.lineTo(...at(p));
  };
  const disc = (p: Point, r: number) => {
    g.beginPath();
    g.arc(...at(p), r, 0, 2 * Math.PI);
    g.fill();
  };
  g.strokeStyle = g.fillStyle = ink;
  switch (prim.k) {
    case "line":
      g.lineWidth = prim.w;
      g.setLineDash(prim.dash ? [5, 4] : []);
      trace(prim.pts);
      g.stroke();
      g.setLineDash([]);
      break;
    case "area":
      g.globalAlpha = prim.alpha;
      trace(prim.pts);
      g.fill();
      g.globalAlpha = 1;
      break;
    case "disc":
      disc(prim.c, prim.r);
      break;
    case "dots":
      for (const p of prim.pts) disc(p, prim.r);
      break;
    case "arrow": {
      const [a, b] = [at(prim.from), at(prim.to)];
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const length = Math.hypot(dx, dy);
      if (length < 1) break;
      const [ux, uy] = [dx / length, dy / length];
      const head = Math.min(3.5 * prim.w + 3, length);
      const base: Point = [b[0] - ux * head, b[1] - uy * head];
      const side = head * 0.45;
      g.lineWidth = prim.w;
      g.beginPath();
      g.moveTo(...a);
      g.lineTo(...base);
      g.stroke();
      g.beginPath();
      g.moveTo(...b);
      g.lineTo(base[0] - uy * side, base[1] + ux * side);
      g.lineTo(base[0] + uy * side, base[1] - ux * side);
      g.fill();
      break;
    }
    case "label":
      g.font = `13px 'IBM Plex Sans', system-ui, sans-serif`;
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.fillText(prim.text, ...at(prim.at));
  }
}

function paint(g: CanvasRenderingContext2D, panel: Panel, w: number, h: number, theme: Theme) {
  const [left, bottom, top] = [panel.axes ? 48 : 8, panel.axes ? 36 : 8, panel.title ? 28 : 10];
  const area = { x: left, y: top, w: w - left - 12, h: h - top - bottom };
  if (area.w < 20 || area.h < 20) return;
  let [x0, y0, x1, y1] = panel.view;
  if (panel.equal) {
    // Widen the looser axis so that one unit has one length.
    const scale = Math.max((x1 - x0) / area.w, (y1 - y0) / area.h);
    const [dx, dy] = [(scale * area.w - (x1 - x0)) / 2, (scale * area.h - (y1 - y0)) / 2];
    [x0, y0, x1, y1] = [x0 - dx, y0 - dy, x1 + dx, y1 + dy];
  }
  const at: Map2 = ([x, y]) => [area.x + ((x - x0) / (x1 - x0)) * area.w, area.y + area.h - ((y - y0) / (y1 - y0)) * area.h];

  g.font = `12px 'IBM Plex Sans', system-ui, sans-serif`;
  g.fillStyle = theme.inks.muted;
  g.textBaseline = "top";
  g.textAlign = "left";
  g.fillText(panel.title, 8, 6);
  if (panel.axes) {
    g.strokeStyle = theme.inks.faint;
    g.lineWidth = 1;
    g.textAlign = "center";
    for (const t of ticks(x0, x1, Math.max(2, area.w / 90))) {
      const x = at([t, y0])[0];
      g.beginPath();
      g.moveTo(x, area.y);
      g.lineTo(x, area.y + area.h);
      g.stroke();
      g.fillText(number(t), x, area.y + area.h + 4);
    }
    g.textAlign = "right";
    g.textBaseline = "middle";
    for (const t of ticks(y0, y1, Math.max(2, area.h / 48))) {
      const y = at([x0, t])[1];
      g.beginPath();
      g.moveTo(area.x, y);
      g.lineTo(area.x + area.w, y);
      g.stroke();
      g.fillText(number(t), area.x - 6, y);
    }
    g.textBaseline = "top";
    g.fillText(panel.axes[0], area.x + area.w, area.y + area.h + 19);
    g.fillText(panel.axes[1], area.x + area.w, 6);
  }
  g.save();
  g.beginPath();
  g.rect(area.x, area.y, area.w, area.h);
  g.clip();
  g.lineJoin = g.lineCap = "round";
  for (const prim of panel.prims) draw(g, prim, at, theme);
  g.restore();
}

/** Draws one panel. Redraws on new props and on resize, at device resolution. */
export function Stage({ panel, theme, label }: { panel: Panel; theme: Theme; label: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const latest = useRef({ panel, theme });
  latest.current = { panel, theme };

  const redraw = () => {
    const canvas = ref.current;
    const g = canvas?.getContext("2d");
    if (!canvas || !g) return;
    const [w, h, scale] = [canvas.clientWidth, canvas.clientHeight, devicePixelRatio];
    const [pw, ph] = [Math.round(w * scale), Math.round(h * scale)];
    if (canvas.width !== pw || canvas.height !== ph) Object.assign(canvas, { width: pw, height: ph });
    g.setTransform(scale, 0, 0, scale, 0, 0);
    g.clearRect(0, 0, w, h);
    paint(g, latest.current.panel, w, h, latest.current.theme);
  };

  useEffect(redraw);
  useEffect(() => {
    const observer = new ResizeObserver(redraw);
    if (ref.current) observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);

  return <canvas ref={ref} className="stage" role="img" aria-label={label} />;
}
