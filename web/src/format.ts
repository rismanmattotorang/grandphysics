export function number(v: number): string {
  const a = Math.abs(v);
  if (a < 1e-12) return "0";
  if (a < 1e-3 || a >= 1e5) return v.toExponential(2).replace("e+", "e");
  const digits = Math.min(4, Math.max(0, 3 - Math.floor(Math.log10(a))));
  return String(Number(v.toFixed(digits)));
}

/** Round tick positions, at most n + 1 of them. */
export function ticks(lo: number, hi: number, n: number): number[] {
  const span = hi - lo;
  if (!(Number.isFinite(span) && span > 0)) return [];
  const raw = span / n;
  const unit = 10 ** Math.floor(Math.log10(raw));
  const step = ([1, 2, 5, 10].find((m) => m * unit >= raw * 0.999) ?? 10) * unit;
  const out: number[] = [];
  for (let k = Math.ceil(lo / step); k * step <= hi + step * 1e-9; k++) out.push(k * step);
  return out;
}
