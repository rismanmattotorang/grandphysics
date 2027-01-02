// The map of the library as data: what `gp export` writes into map.bin and map.json.
// The layout of the bytes is `Atlas::to_bytes` in crates/gp-graph/src/atlas.rs.

export interface Group {
  name: string;
  size: number;
  x: number;
  y: number;
  r: number;
}

interface Words {
  groups: Group[];
  modularity: number;
  relations: [string, string][];
  kinds: string[];
  ids: string[];
  titles: Record<string, string>;
  files: string[];
  at: [number, number][];
}

export const DECLARATION = 0;
export const DOC = 1;
export const SCENE = 2;
export const CONCEPT = 3;
const KIND = 7;
const MINOR = 8;
const OPEN = 16;
/** Bytes before the first column. */
const HEAD = 44;

export interface Atlas {
  n: number;
  x: Float32Array;
  y: Float32Array;
  r: Float32Array;
  depth: Uint16Array;
  group: Uint16Array;
  flags: Uint8Array;
  /** The links of `i` are `first[i]` to `first[i + 1]`. */
  first: Uint32Array;
  to: Uint32Array;
  /** The relation in the top byte, the line below. */
  tag: Uint32Array;
  /** For each thing, the links that end there. */
  backFirst: Uint32Array;
  from: Uint32Array;
  backLink: Uint32Array;
  words: Words;
  index: Map<string, number>;
  /** Half of the width of the whole map. */
  reach: number;
}

/** A link as seen from one of its ends. */
export interface Link {
  other: number;
  relation: number;
  forward: boolean;
  line: number;
}

export function read(bytes: ArrayBuffer, words: Words): Atlas {
  const head = new DataView(bytes);
  const n = head.getUint32(4, true);
  const m = head.getUint32(8, true);
  const column = (k: number) => HEAD + 4 * n * k;
  const links = column(4) + 4;
  const small = links + 8 * m;
  if (small + 5 * n !== bytes.byteLength || words.ids.length !== n) throw new Error("The map and its words do not belong together.");
  const first = new Uint32Array(bytes, column(3), n + 1);
  const to = new Uint32Array(bytes, links, m);
  const backFirst = new Uint32Array(n + 1);
  for (let l = 0; l < m; l++) backFirst[to[l]! + 1]!++;
  for (let i = 0; i < n; i++) backFirst[i + 1]! += backFirst[i]!;
  const next = backFirst.slice();
  const from = new Uint32Array(m);
  const backLink = new Uint32Array(m);
  for (let i = 0; i < n; i++) {
    for (let l = first[i]!; l < first[i + 1]!; l++) {
      const at = next[to[l]!]!++;
      from[at] = i;
      backLink[at] = l;
    }
  }
  const x = new Float32Array(bytes, column(0), n);
  const y = new Float32Array(bytes, column(1), n);
  let reach = 1;
  for (let i = 0; i < n; i++) reach = Math.max(reach, Math.abs(x[i]!), Math.abs(y[i]!));
  return {
    n,
    x,
    y,
    r: new Float32Array(bytes, column(2), n),
    first,
    to,
    tag: new Uint32Array(bytes, links + 4 * m, m),
    depth: new Uint16Array(bytes, small, n),
    group: new Uint16Array(bytes, small + 2 * n, n),
    flags: new Uint8Array(bytes, small + 4 * n, n),
    backFirst,
    from,
    backLink,
    words,
    index: new Map(words.ids.map((id, i) => [id, i])),
    reach,
  };
}

export const kind = (a: Atlas, i: number) => a.flags[i]! & KIND;
export const minor = (a: Atlas, i: number) => (a.flags[i]! & MINOR) > 0;
export const open = (a: Atlas, i: number) => (a.flags[i]! & OPEN) > 0;

/** The full name: that of the declaration, or the title. */
export const title = (a: Atlas, i: number) => a.words.titles[i] ?? a.words.ids[i]!.slice("decl:".length);

/** The end of a long name, which is what fits on a picture. */
export function short(a: Atlas, i: number): string {
  const t = title(a, i);
  // Headings carry their number in the file, which says nothing here.
  const s = kind(a, i) === DECLARATION ? t.split(".").slice(-1)[0]! : t.replace(/^([A-Z]|\d+|[ivx]+)(\.\d+)*\.\s+/, "");
  return s.length > 34 ? `${s.slice(0, 33)}…` : s;
}

export function links(a: Atlas, i: number): Link[] {
  const out: Link[] = [];
  const add = (other: number, l: number, forward: boolean) => out.push({ other, forward, relation: a.tag[l]! >>> 24, line: a.tag[l]! & 0xffffff });
  for (let l = a.first[i]!; l < a.first[i + 1]!; l++) add(a.to[l]!, l, true);
  for (let k = a.backFirst[i]!; k < a.backFirst[i + 1]!; k++) add(a.from[k]!, a.backLink[k]!, false);
  return out;
}

export const degree = (a: Atlas, i: number) => a.first[i + 1]! - a.first[i]! + a.backFirst[i + 1]! - a.backFirst[i]!;

/** Where a link was seen: in the file of its first end. */
export function seen(a: Atlas, from: number, line: number): string {
  const file = a.words.files[a.words.at[from]![0]]!;
  return line ? `${file}:${line}` : file;
}

/** What a search finds: names that contain every word, whole names and heavy things first. */
export function find(a: Atlas, query: string, limit: number): number[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const hits: [number, number][] = [];
  for (let i = 0; i < a.n; i++) {
    const t = title(a, i).toLowerCase();
    if (!words.every((w) => t.includes(w))) continue;
    const last = t.split(".").slice(-1)[0]!;
    const exact = t === query.toLowerCase() ? 1000 : last === words.join("") ? 60 : 0;
    const special = kind(a, i) === SCENE ? 40 : kind(a, i) === CONCEPT ? 30 : 0;
    hits.push([exact + special + a.r[i]! - 0.25 * t.length - (minor(a, i) ? 30 : 0), i]);
  }
  return hits.sort((p, q) => q[0] - p[0]).slice(0, limit).map((h) => h[1]);
}

/** One of four colors for each group, so that groups side by side differ, as on a map of countries. */
export function colors(groups: Group[]): Uint8Array {
  const out = new Uint8Array(groups.length);
  groups.forEach((g, i) => {
    const near = [0, 0, 0, 0];
    for (let j = 0; j < i; j++) {
      const o = groups[j]!;
      const gap = Math.hypot(g.x - o.x, g.y - o.y) / (g.r + o.r);
      if (gap < 3) near[out[j]!]! += 1 / (0.2 + gap) ** 2;
    }
    out[i] = near.indexOf(Math.min(...near));
  });
  return out;
}
