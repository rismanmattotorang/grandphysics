import { type LineCustomSvgLayerProps, type LineSeries, ResponsiveLine } from "@nivo/line";
import { memo, useMemo } from "react";
import type { Chart } from "./core";
import { number, ticks } from "./format";
import type { Theme } from "./theme";

const MARGIN = { top: 10, right: 16, bottom: 42, left: 56 };

const KEPT = " (kept)";

/** Kept runs are dashed, so that no reading depends on colour alone. */
function Curves<S extends LineSeries>({ series, lineGenerator }: LineCustomSvgLayerProps<S>) {
  return series.map((s) => {
    const kept = String(s.id).endsWith(KEPT);
    return <path key={s.id} d={lineGenerator(s.data.map((d) => d.position)) ?? undefined} fill="none" stroke={s.color} strokeWidth={kept ? 1.5 : 2} strokeDasharray={kept ? "4 4" : undefined} opacity={kept ? 0.7 : 1} />;
  });
}

const Lines = memo(function Lines({ chart, kept, theme }: { chart: Chart; kept?: Chart; theme: Theme }) {
  const { data, x, y } = useMemo(() => {
    const series = [...(kept?.series.map((s) => ({ ...s, label: s.label + KEPT })) ?? []), ...chart.series];
    const all = series.flatMap((s) => s.pts);
    const range = (k: 0 | 1) => {
      const v = all.map((p) => p[k]);
      return [Math.min(...v), Math.max(...v)] as const;
    };
    const [[x0, x1], [y0, y1]] = [range(0), range(1)];
    const pad = y1 - y0 > 1e-9 * Math.abs(y1) ? 0.08 * (y1 - y0) : 0.1 * Math.max(1, Math.abs(y1));
    return {
      data: series.map((s) => ({ id: s.label, color: theme.inks[s.ink], data: s.pts.map(([x, y]) => ({ x, y })) })),
      x: [x0, x1] as const,
      y: [y0 - pad, y1 + pad] as const,
    };
  }, [chart, kept, theme]);

  return (
    <ResponsiveLine
      ariaLabel={`${chart.title} against ${chart.x}`}
      data={data}
      margin={MARGIN}
      colors={(s) => s.color}
      lineWidth={2}
      enablePoints={false}
      enableSlices="x"
      animate={false}
      layers={["grid", "axes", Curves, "crosshair", "slices"]}
      xScale={{ type: "linear", min: x[0], max: x[1] }}
      yScale={{ type: "linear", min: y[0], max: y[1] }}
      gridXValues={ticks(...x, 6)}
      gridYValues={ticks(...y, 4)}
      axisBottom={{ tickValues: ticks(...x, 6), tickSize: 0, tickPadding: 6, format: number, legend: chart.x, legendPosition: "end", legendOffset: 32 }}
      axisLeft={{ tickValues: ticks(...y, 4), tickSize: 0, tickPadding: 6, format: number }}
      theme={{
        text: { fontFamily: "inherit", fontSize: 11, fill: theme.inks.muted },
        axis: { legend: { text: { fill: theme.inks.muted, fontSize: 11 } }, ticks: { text: { fill: theme.inks.muted } } },
        grid: { line: { stroke: theme.inks.faint, strokeWidth: 1 } },
        crosshair: { line: { stroke: theme.inks.muted, strokeDasharray: "none" } },
      }}
      sliceTooltip={({ slice }) => (
        <div className="tooltip">
          <div className="muted">
            {chart.x}: {number(Number(slice.points[0]?.data.x))}
          </div>
          {slice.points.map((p) => (
            <div key={p.id}>
              <i style={{ background: p.seriesColor }} /> {p.seriesId} <b>{number(Number(p.data.y))}</b>
            </div>
          ))}
        </div>
      )}
    />
  );
});

/** Evenly spaced rows, enough to read the curve without the picture. */
function rows(chart: Chart) {
  const first = chart.series[0]?.pts ?? [];
  const every = Math.max(1, Math.ceil(first.length / 12));
  return first.filter((_, i) => i % every === 0).map(([x], i) => ({ x, y: chart.series.map((s) => s.pts[i * every]?.[1]) }));
}

/** A Nivo line chart. Only the time cursor moves while a scene plays. */
export function Plot({ chart, kept, cursor, theme }: { chart: Chart; kept?: Chart; cursor: number; theme: Theme }) {
  const xs = chart.series[0]?.pts ?? [];
  const [lo, hi] = [xs[0]?.[0] ?? 0, xs.at(-1)?.[0] ?? 1];
  const at = Math.min(1, Math.max(0, (cursor - lo) / (hi - lo)));
  return (
    <figure className="plot">
      <figcaption>
        <strong>{chart.title}</strong> <span className="muted">{chart.y}</span>
        {chart.series.length > 1 && (
          <span className="legend">
            {chart.series.map((s) => (
              <span key={s.label}>
                <i style={{ background: theme.inks[s.ink] }} /> {s.label}
              </span>
            ))}
          </span>
        )}
      </figcaption>
      <div className="plot-area">
        <Lines chart={chart} kept={kept} theme={theme} />
        {chart.timeline && (
          <div className="cursor-track" style={{ inset: `${MARGIN.top}px ${MARGIN.right}px ${MARGIN.bottom}px ${MARGIN.left}px` }}>
            <div className="cursor" style={{ left: `${at * 100}%` }} />
          </div>
        )}
      </div>
      <details>
        <summary>Show as a table</summary>
        <table>
          <thead>
            <tr>
              <th>{chart.x}</th>
              {chart.series.map((s) => (
                <th key={s.label}>{s.label}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows(chart).map((r) => (
              <tr key={r.x}>
                <td>{number(r.x)}</td>
                {r.y.map((v, i) => (
                  <td key={chart.series[i]?.label}>{v === undefined ? "" : number(v)}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}
