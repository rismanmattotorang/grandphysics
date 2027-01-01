import type { Frame, Panel, Point } from "./core";

/** The first panel without its frame and words, or the particles of a box seen at an angle. */
export function picture(frame: Frame): Panel {
  const first = frame.panels[0];
  if (first && !frame.cloud?.length) return { ...first, title: "", axes: null, prims: first.prims.filter((p) => p.k !== "label") };
  const pts = (frame.cloud ?? []).map(([x, y, z]): Point => [x - 0.5 + 0.35 * (z - 0.5), y - 0.5 + 0.2 * (z - 0.5)]);
  return { title: "", axes: null, equal: true, view: [-0.9, -0.7, 0.9, 0.7], prims: [{ k: "dots", pts, r: 2, ink: "primary" }] };
}
