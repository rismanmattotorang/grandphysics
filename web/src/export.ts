import type { Chart } from "./core";
import type { Theme } from "./theme";

function download(blob: Blob, name: string) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

export const save = (text: string, name: string) => download(new Blob([text], { type: "text/csv" }), name);

/** One row for each point. Series may have points of their own, so each row names its series. */
export function table(chart: Chart): string {
  const cell = (s: string) => `"${s.replaceAll('"', '""')}"`;
  const rows = chart.series.flatMap((s) => s.pts.map(([x, y]) => `${cell(s.label)},${x},${y}`));
  return [`series,${cell(chart.x)},${cell(chart.y)}`, ...rows].join("\n") + "\n";
}

/** All panels side by side, on the surface of the current theme. */
export function savePicture(stages: HTMLElement, name: string, theme: Theme) {
  const parts = [...stages.querySelectorAll("canvas")];
  const out = document.createElement("canvas");
  out.width = parts.reduce((w, c) => w + c.width, 0);
  out.height = Math.max(0, ...parts.map((c) => c.height));
  const g = out.getContext("2d");
  if (!g || !out.width) return;
  g.fillStyle = theme.dark ? "#0d1426" : "#fbfcfe";
  g.fillRect(0, 0, out.width, out.height);
  let x = 0;
  for (const c of parts) {
    g.drawImage(c, x, 0);
    x += c.width;
  }
  out.toBlob((blob) => blob && download(blob, name));
}
