import { useEffect, useRef } from "react";
import type { Panel } from "./core";
import { paint } from "./paint";
import type { Theme } from "./theme";

/** Draws one panel. Redraws on new props and on resize, at device resolution. */
export function Stage({ panel, theme, label, ghost }: { panel: Panel; theme: Theme; label: string; ghost?: Panel }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const latest = useRef({ panel, theme, ghost });
  latest.current = { panel, theme, ghost };

  const redraw = () => {
    const canvas = ref.current;
    const g = canvas?.getContext("2d");
    if (!canvas || !g) return;
    const [w, h, scale] = [canvas.clientWidth, canvas.clientHeight, devicePixelRatio];
    const [pw, ph] = [Math.round(w * scale), Math.round(h * scale)];
    if (canvas.width !== pw || canvas.height !== ph) Object.assign(canvas, { width: pw, height: ph });
    g.setTransform(scale, 0, 0, scale, 0, 0);
    g.clearRect(0, 0, w, h);
    paint(g, latest.current.panel, w, h, latest.current.theme, latest.current.ghost);
  };

  useEffect(redraw);
  useEffect(() => {
    const observer = new ResizeObserver(redraw);
    if (ref.current) observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);

  return <canvas ref={ref} className="stage" role="img" aria-label={label} />;
}
