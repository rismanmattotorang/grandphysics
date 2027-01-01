import { useEffect, useMemo, useState } from "react";
import type { Chart, Core, Params, Point, Readout, Source, Spec } from "./core";
import { number } from "./format";
import { Plot } from "./Plot";
import type { Theme } from "./theme";

const POINTS = 41;

/** Charts one reading against one slider. Runs a little at a time, so the page stays responsive. */
export function Sweep({ core, source, spec, params, readouts, t, theme }: { core: Core; source: Source; spec: Spec; params: Params; readouts: Readout[]; t: number; theme: Theme }) {
  const sliders = spec.params.filter((p) => !p.options?.length);
  const [slider, setSlider] = useState(sliders.find((p) => spec.challenge && p.id in spec.challenge.to)?.id ?? sliders[0]?.id ?? "");
  const [reading, setReading] = useState(spec.challenge?.reading ?? readouts[0]?.label ?? "");
  const [at, setAt] = useState(t);
  const [run, setRun] = useState<{ pts: Point[]; worst: number }>({ pts: [], worst: 0 });
  const p = sliders.find((p) => p.id === slider);
  // The swept slider itself must not restart the sweep when it moves.
  const others = JSON.stringify({ ...params, [slider]: 0 });

  useEffect(() => {
    if (!p) return;
    const steps = Math.min(POINTS - 1, Math.round((p.max - p.min) / p.step));
    const pts: Point[] = [];
    let worst = 0;
    let timer = 0;
    const work = () => {
      const until = performance.now() + 12;
      while (pts.length <= steps && performance.now() < until) {
        const x = p.min + ((p.max - p.min) * pts.length) / steps;
        const s = core.sample(source, { ...(JSON.parse(others) as Params), [p.id]: x }, at);
        pts.push([x, s.readouts.find((r) => r.label === reading)?.value ?? 0]);
        worst = Math.max(worst, s.worst_law);
      }
      setRun({ pts: [...pts], worst });
      if (pts.length <= steps) timer = window.setTimeout(work);
    };
    timer = window.setTimeout(work, 150);
    return () => clearTimeout(timer);
  }, [core, source, others, p, reading, at]);

  const unit = readouts.find((r) => r.label === reading)?.unit;
  const chart = useMemo<Chart | null>(
    () => (p && run.pts.length > 1 ? { title: reading, x: `${p.label} ${p.unit && `(${p.unit})`}`, y: unit ?? "", timeline: true, series: [{ label: reading, ink: "primary", pts: run.pts }] } : null),
    [p, run.pts, reading, unit],
  );
  const held = run.worst <= 1 ? "✓ Every law held in all" : "! A law failed in at least one of";
  const said = chart ? `${held} ${run.pts.length} runs of this sweep.` : "Running the sweep";
  if (!p) return <p className="muted">This scene has no slider to sweep.</p>;
  return (
    <div className="sweep">
      <div className="sweep-controls">
        <label>
          Chart
          <select value={reading} onChange={(e) => setReading(e.target.value)}>
            {readouts.map((r) => <option key={r.label}>{r.label}</option>)}
          </select>
        </label>
        <label>
          against
          <select value={slider} onChange={(e) => setSlider(e.target.value)}>
            {sliders.map((p) => <option key={p.id} value={p.id}>{p.label}</option>)}
          </select>
        </label>
        <button type="button" className="quiet" onClick={() => setAt(t)}>
          Read at {number(Number(at.toFixed(2)))} s. Use the time on screen
        </button>
      </div>
      {chart && <Plot chart={chart} cursor={params[p.id] ?? p.default} theme={theme} />}
      <p className="muted small" role="status">
        {said}
      </p>
    </div>
  );
}
