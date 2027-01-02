import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Core, Step } from "./core";
import type { Theme } from "./theme";

/** The names that `gp export` writes beside the bytes of the map. */
interface Names {
  kinds: string[];
  relations: [string, string][];
  groups: { name: string; size: number; x: number; y: number; r: number }[];
  /** An id, and a title where the id does not hold it. */
  things: [string, string][];
}

interface Atlas extends Names {
  n: number;
  x: Float32Array;
  y: Float32Array;
  r: Float32Array;
  first: Uint32Array;
  to: Uint32Array;
  tag: Uint32Array;
  depth: Uint16Array;
  flags: Uint8Array;
  index: Map<string, number>;
}

const KIND = 7;
const MINOR = 8;
const OPEN = 16;
const DECLARATION = 0;
const DOC = 1;
const SCENE = 2;
/** Headings and membership would cover everything with lines. */
const DRAWN = new Set([0, 1, 2, 4, 5]);
const AROUND = 22;
const WORDS = ["theorem or definition", "note in a file", "simulation", "concept"];

let atlas: Promise<Atlas> | null = null;

function load(core: Core): Promise<Atlas> {
  atlas ??= (async () => {
    const [bytes, names] = await Promise.all([fetch("./data/map.bin"), fetch("./data/map.json")]);
    if (!bytes.ok || !names.ok || !names.headers.get("content-type")?.includes("json")) throw new Error("The map is missing");
    const b = await bytes.arrayBuffer();
    if (!core.map(b)) throw new Error("The map is damaged");
    const [n = 0, m = 0] = new Uint32Array(b, 4, 2);
    let at = 44;
    const take = <T,>(make: new (b: ArrayBuffer, at: number, k: number) => T, k: number, size: number) => {
      const part = new make(b, at, k);
      at += k * size;
      return part;
    };
    const x = take(Float32Array, n, 4);
    const y = take(Float32Array, n, 4);
    const r = take(Float32Array, n, 4);
    const first = take(Uint32Array, n + 1, 4);
    const to = take(Uint32Array, m, 4);
    const tag = take(Uint32Array, m, 4);
    const depth = take(Uint16Array, n, 2);
    at += 2 * n;
    const flags = take(Uint8Array, n, 1);
    const all = (await names.json()) as Names;
    return { ...all, n, x, y, r, first, to, tag, depth, flags, index: new Map(all.things.map(([id], i) => [id, i])) };
  })();
  atlas.catch(() => (atlas = null));
  return atlas;
}

const title = (a: Atlas, i: number) => a.things[i]?.[1] || (a.things[i]?.[0].replace(/^\w+:/, "") ?? "");
/** Long Lean names may break after a dot. */
const broken = (t: string) => t.split(/(?<=\.)(?=\w)/).flatMap((part, i) => (i ? [<wbr key={i} />, part] : [part]));
const short = (a: Atlas, i: number) => {
  const t = title(a, i);
  const end = kind(a, i) === DECLARATION ? t.split(".").slice(-1)[0]! : t;
  return end.length > 26 ? `${end.slice(0, 25)}…` : end;
};
const kind = (a: Atlas, i: number) => (a.flags[i] ?? 0) & KIND;
const mapLink = (...ids: string[]) => `#map/${ids.map(encodeURIComponent).join("%20to%20")}`;

/** Where the player explains a thing. */
function page(a: Atlas, i: number): { href: string; text: string } | null {
  const id = a.things[i]?.[0] ?? "";
  const rest = id.slice(id.indexOf(":") + 1);
  if (id.startsWith("decl:")) return { href: `#library/${encodeURIComponent(rest)}`, text: "Read it in the library" };
  if (id.startsWith("scene:")) return { href: `#${rest}`, text: "See it move" };
  if (id.startsWith("concept:")) return { href: `#library/topic:${encodeURIComponent(rest)}`, text: "Everything that names it" };
  return null;
}

const SPOTS = `#version 300 es
in vec2 at; in float size; in vec3 ink; in float held; in float least;
uniform vec2 centre, half_; uniform float zoom, ratio, calm;
out vec3 c; out float a;
void main() {
  gl_Position = vec4((at - centre) * zoom / half_ * vec2(1, -1), 0, 1);
  gl_PointSize = clamp(2.0 * size * zoom, max(least, 7.0 * held), 90.0) * ratio;
  c = ink; a = mix(1.0, 0.16, calm * (1.0 - held));
}`;
const DISC = `#version 300 es
precision mediump float; in vec3 c; in float a; out vec4 o;
void main() {
  float d = length(gl_PointCoord - 0.5) * 2.0;
  float edge = fwidth(d);
  o = vec4(c, a) * (1.0 - smoothstep(1.0 - edge, 1.0, d));
  o.rgb = c * o.a;
}`;
const LINES = `#version 300 es
in vec2 at; uniform vec2 centre, half_; uniform float zoom;
void main() { gl_Position = vec4((at - centre) * zoom / half_ * vec2(1, -1), 0, 1); }`;
const FLAT = `#version 300 es
precision mediump float; uniform vec4 ink; out vec4 o; void main() { o = vec4(ink.rgb * ink.a, ink.a); }`;

const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255) as [number, number, number];

interface View {
  x: number;
  y: number;
  zoom: number;
}

/** Draws the whole library. Returns null where the browser has no WebGL 2. */
function painter(canvas: HTMLCanvasElement, a: Atlas) {
  const gl = canvas.getContext("webgl2", { antialias: true, premultipliedAlpha: true, preserveDrawingBuffer: true });
  if (!gl) return null;
  const program = (vertex: string, fragment: string) => {
    const p = gl.createProgram();
    for (const [type, text] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, text);
      gl.compileShader(s);
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    return p;
  };
  const buffer = (data: BufferSource) => {
    const b = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, b);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    return b;
  };
  const spots = program(SPOTS, DISC);
  const lines = program(LINES, FLAT);
  const places = new Float32Array(3 * a.n);
  for (let i = 0; i < a.n; i++) places.set([a.x[i]!, a.y[i]!, a.r[i]!], 3 * i);
  const ends: number[] = [];
  for (let i = 0; i < a.n; i++)
    for (let k = a.first[i]!; k < a.first[i + 1]!; k++)
      if (DRAWN.has(a.tag[k]! >>> 24)) ends.push(a.x[i]!, a.y[i]!, a.x[a.to[k]!]!, a.y[a.to[k]!]!);
  const placeBuffer = buffer(places);
  // Scenes and concepts are few. They must be seen among the many theorems from far away too.
  const leastBuffer = buffer(Float32Array.from(a.flags, (f) => ((f & KIND) >= SCENE ? 6 : f & KIND ? 1.6 : 2)));
  const inkBuffer = buffer(new Float32Array(3 * a.n));
  const heldBuffer = buffer(new Float32Array(a.n));
  const lineBuffer = buffer(new Float32Array(ends));
  const nearBuffer = gl.createBuffer();
  let near = 0;
  const attribute = (p: WebGLProgram, name: string, b: WebGLBuffer | null, size: number, stride = 0, offset = 0) => {
    const at = gl.getAttribLocation(p, name);
    gl.bindBuffer(gl.ARRAY_BUFFER, b);
    gl.enableVertexAttribArray(at);
    gl.vertexAttribPointer(at, size, gl.FLOAT, false, stride, offset);
  };
  const number = (p: WebGLProgram, name: string, ...v: number[]) => {
    const at = gl.getUniformLocation(p, name);
    if (v.length === 1) gl.uniform1f(at, v[0]!);
    else if (v.length === 2) gl.uniform2f(at, v[0]!, v[1]!);
    else gl.uniform4f(at, v[0]!, v[1]!, v[2]!, v[3]!);
  };
  return {
    paint(theme: Theme, byDepth: boolean) {
      const i = theme.inks;
      const kinds = [i.primary, i.muted, i.secondary, i.tertiary].map(rgb);
      const [open, low, high] = [rgb(i.warm), rgb(theme.dark ? i.faint : "#bccbf5"), rgb(theme.dark ? "#b9ccff" : "#10318f")];
      const ink = new Float32Array(3 * a.n);
      for (let k = 0; k < a.n; k++) {
        const f = a.flags[k]!;
        const s = Math.min(1, Math.sqrt(a.depth[k]! / 24));
        ink.set(byDepth ? [0, 1, 2].map((c) => low[c]! + s * (high[c]! - low[c]!)) : f & OPEN ? open : kinds[f & KIND]!, 3 * k);
      }
      gl.bindBuffer(gl.ARRAY_BUFFER, inkBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, ink, gl.STATIC_DRAW);
    },
    /** Holds these things in full colour, with lines from the first one or along the way. */
    hold(things: number[], pairs: [number, number][]) {
      const held = new Float32Array(a.n);
      for (const t of things) held[t] = 1;
      gl.bindBuffer(gl.ARRAY_BUFFER, heldBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, held, gl.STATIC_DRAW);
      near = pairs.length * 2;
      gl.bindBuffer(gl.ARRAY_BUFFER, nearBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(pairs.flatMap(([p, q]) => [a.x[p]!, a.y[p]!, a.x[q]!, a.y[q]!])), gl.DYNAMIC_DRAW);
    },
    draw(v: View, theme: Theme, calm: boolean) {
      const ratio = devicePixelRatio;
      const [w, h] = [canvas.clientWidth, canvas.clientHeight];
      if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
        canvas.width = Math.round(w * ratio);
        canvas.height = Math.round(h * ratio);
      }
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      const view = (p: WebGLProgram) => {
        gl.useProgram(p);
        number(p, "centre", v.x, v.y);
        number(p, "half_", w / 2, h / 2);
        number(p, "zoom", v.zoom);
      };
      view(lines);
      attribute(lines, "at", lineBuffer, 2);
      const fade = Math.min(0.2, 0.018 + 0.06 * v.zoom) * (calm ? 0.35 : 1);
      number(lines, "ink", ...rgb(theme.inks.muted), fade);
      gl.drawArrays(gl.LINES, 0, ends.length / 2);
      if (near) {
        attribute(lines, "at", nearBuffer, 2);
        number(lines, "ink", ...rgb(theme.inks.text), 0.55);
        gl.drawArrays(gl.LINES, 0, near);
      }
      view(spots);
      number(spots, "ratio", ratio);
      number(spots, "calm", calm ? 1 : 0);
      attribute(spots, "at", placeBuffer, 2, 12, 0);
      attribute(spots, "size", placeBuffer, 1, 12, 8);
      attribute(spots, "ink", inkBuffer, 3);
      attribute(spots, "held", heldBuffer, 1);
      attribute(spots, "least", leastBuffer, 1);
      gl.drawArrays(gl.POINTS, 0, a.n);
    },
  };
}

interface Label {
  text: string;
  x: number;
  y: number;
  group: boolean;
}

/** Names that fit on the picture without covering each other. Large groups come first, then heavy things. */
function labels(a: Atlas, heavy: number[], v: View, w: number, h: number, held: number[]): Label[] {
  const taken: [number, number, number, number][] = [];
  const out: Label[] = [];
  const put = (text: string, wx: number, wy: number, group: boolean, drop = 0) => {
    const x = (wx - v.x) * v.zoom + w / 2;
    const y = (wy - v.y) * v.zoom + h / 2 + drop;
    const [hw, hh] = [text.length * (group ? 4.1 : 3.4) + 6, group ? 12 : 10];
    if (x - hw < 4 || x + hw > w - 4 || y - hh < 4 || y + hh > h - 4) return;
    if (taken.some(([l, t, r, b]) => x - hw < r && x + hw > l && y - hh < b && y + hh > t)) return;
    taken.push([x - hw, y - hh, x + hw, y + hh]);
    out.push({ text, x, y, group });
  };
  for (const i of held) put(short(a, i), a.x[i]!, a.y[i]!, false, a.r[i]! * v.zoom + 11);
  if (!held.length) for (const g of a.groups) if (g.size >= 40 && out.length < 26) put(g.name, g.x, g.y, true);
  for (const i of heavy) {
    if (out.length > 70) break;
    if (a.r[i]! * v.zoom > 7) put(short(a, i), a.x[i]!, a.y[i]!, false, Math.min(45, a.r[i]! * v.zoom) + 10);
  }
  return out;
}

function Finder({ a, label, pick }: { a: Atlas; label: string; pick: (i: number) => void }) {
  const [query, setQuery] = useState("");
  const found = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    const hits: [number, number][] = [];
    for (let i = 0; i < a.n; i++) {
      const t = title(a, i).toLowerCase();
      // Concepts and simulations are few, and what people usually mean.
      if (words.every((w) => t.includes(w))) hits.push([t.length + (kind(a, i) >= SCENE ? 0 : 30) + (a.flags[i]! & MINOR ? 60 : 0), i]);
    }
    return hits.sort((p, q) => p[0] - q[0]).slice(0, 8).map((h) => h[1]);
  }, [a, query]);
  const choose = (i: number) => {
    setQuery("");
    pick(i);
  };
  return (
    <form
      className="finder"
      onSubmit={(e) => {
        e.preventDefault();
        if (found[0] !== undefined) choose(found[0]);
      }}
    >
      <input type="search" id={label === "Find a thing" ? "search" : undefined} placeholder={label} aria-label={label} value={query} onChange={(e) => setQuery(e.target.value)} />
      {query && (
        <ul>
          {found.map((i) => (
            <li key={i}>
              <button type="button" className="plain" onClick={() => choose(i)}>
                <span>{title(a, i)}</span> <small>{WORDS[kind(a, i)]}</small>
              </button>
            </li>
          ))}
          {!found.length && <li className="muted small">Nothing has this name.</li>}
        </ul>
      )}
    </form>
  );
}

/** What is around a thing, as a picture with real links. */
function Around({ a, core, at, theme }: { a: Atlas; core: Core; at: number; theme: Theme }) {
  const spots = useMemo(() => core.around(at, AROUND), [core, at]);
  const pairs = useMemo(() => {
    const here = new Map(spots.map((s) => [s.thing, s]));
    return spots.flatMap((s) => {
      const out = [];
      for (let k = a.first[s.thing]!; k < a.first[s.thing + 1]!; k++) {
        const other = here.get(a.to[k]!);
        if (other && other !== s) out.push([s, other] as const);
      }
      return out;
    });
  }, [a, spots]);
  const inks = [theme.inks.primary, theme.inks.muted, theme.inks.secondary, theme.inks.tertiary];
  const xs = spots.map((s) => s.x);
  const ys = spots.map((s) => s.y);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const [W, H] = [340, 300];
  // Names must not cover each other. The nearest things come first.
  const taken: [number, number][] = [];
  const scale = Math.min((W - 110) / Math.max(1, x1 - x0), (H - 50) / Math.max(1, y1 - y0));
  const px = (x: number) => W / 2 + (x - (x0 + x1) / 2) * scale;
  const py = (y: number) => H / 2 + (y - (y0 + y1) / 2) * scale;
  const names = spots.map((s) => {
    const half = short(a, s.thing).length * 2.6 + 4;
    const [x, y] = [Math.min(W - half, Math.max(half, px(s.x))), py(s.y) + (s.thing === at ? 20 : 15)];
    if (taken.some(([tx, ty]) => Math.abs(tx - x) < 105 && Math.abs(ty - y) < 12)) return null;
    taken.push([x, y]);
    return (
      <text key={s.thing} x={x} y={y} textAnchor="middle" fontWeight={s.thing === at ? 600 : 400}>
        {short(a, s.thing)}
      </text>
    );
  });
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="around" role="group" aria-label={`What is around ${title(a, at)}`}>
      {pairs.map(([p, q]) => (
        <line key={`${p.thing}-${q.thing}`} x1={px(p.x)} y1={py(p.y)} x2={px(q.x)} y2={py(q.y)} stroke={theme.inks.muted} strokeOpacity={p.thing === at || q.thing === at ? 0.6 : 0.2} />
      ))}
      {spots.map((s, i) => (
        <a key={s.thing} href={mapLink(a.things[s.thing]![0])} aria-label={`${title(a, s.thing)}, ${WORDS[kind(a, s.thing)]}`}>
          <title>{title(a, s.thing)}</title>
          <circle cx={px(s.x)} cy={py(s.y)} r={s.thing === at ? 8 : 5} fill={inks[kind(a, s.thing)]} />
          {names[i]}
        </a>
      ))}
    </svg>
  );
}

/** The whole library as a picture. `place` is the id of a thing, or two of them with " to " between. */
export default function LibraryMap({ core, theme, place, logo }: { core: Core; theme: Theme; place: string; logo: string }) {
  const [a, setAtlas] = useState<Atlas | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    load(core).then(setAtlas, (e: unknown) => setError(e instanceof Error ? e.message : String(e)));
  }, [core]);

  const canvas = useRef<HTMLCanvasElement>(null);
  const tools = useRef<ReturnType<typeof painter>>(null);
  const view = useRef<View>({ x: 0, y: 0, zoom: 0.05 });
  const [named, setNamed] = useState<Label[]>([]);
  const [byDepth, setByDepth] = useState(false);
  const [hover, setHover] = useState<{ i: number; x: number; y: number } | null>(null);

  const [from, to] = useMemo(() => {
    if (!a || !place) return [undefined, undefined];
    const whole = a.index.get(place);
    if (whole !== undefined) return [whole, undefined];
    const cut = place.indexOf(" to ");
    return cut < 0 ? [undefined, undefined] : [a.index.get(place.slice(0, cut)), a.index.get(place.slice(cut + 4))];
  }, [a, place]);
  const way = useMemo<Step[] | null | undefined>(() => (from === undefined || to === undefined ? undefined : core.way(from, to)), [core, from, to]);
  const heavy = useMemo(() => {
    if (!a) return [];
    const all = Array.from({ length: a.n }, (_, i) => i).filter((i) => kind(a, i) !== DOC);
    return all.sort((p, q) => a.r[q]! - a.r[p]!).slice(0, 4000);
  }, [a]);
  const held = useMemo(() => {
    if (!a || from === undefined) return [];
    if (way) return [from, ...way.map((s) => s.to)];
    return [from];
  }, [a, from, way]);

  const asked = useRef(0);
  const draw = useCallback(() => {
    cancelAnimationFrame(asked.current);
    asked.current = requestAnimationFrame(() => {
      const c = canvas.current;
      if (!a || !c) return;
      tools.current?.draw(view.current, theme, from !== undefined);
      setNamed(labels(a, heavy, view.current, c.clientWidth, c.clientHeight, held));
    });
  }, [a, from, heavy, held, theme]);

  /** Moves the picture to a new place, so that the eye can follow. */
  const trip = useRef(0);
  const fresh = useRef(true);
  const travel = useCallback(
    (end: View) => {
      cancelAnimationFrame(trip.current);
      const start = view.current;
      const began = performance.now();
      const still = fresh.current || matchMedia("(prefers-reduced-motion: reduce)").matches;
      fresh.current = false;
      const step = () => {
        const t = still ? 1 : Math.min(1, (performance.now() - began) / 900);
        const k = t * t * (3 - 2 * t);
        const zoom = start.zoom * (end.zoom / start.zoom) ** k;
        // In step with the zoom, so that the end stays in sight.
        const far = Math.abs(end.zoom / start.zoom - 1) < 0.01 ? k : (1 / start.zoom - 1 / zoom) / (1 / start.zoom - 1 / end.zoom);
        view.current = { x: start.x + (end.x - start.x) * far, y: start.y + (end.y - start.y) * far, zoom };
        draw();
        if (t < 1) trip.current = requestAnimationFrame(step);
      };
      step();
    },
    [draw],
  );

  const fit = useCallback(
    (things?: number[]) => {
      const c = canvas.current;
      if (!a || !c) return;
      const all = things ?? a.groups.filter((g) => g.size >= 40);
      const xs = things ? things.map((i) => a.x[i]!) : a.groups.filter((g) => g.size >= 40).flatMap((g) => [g.x - g.r, g.x + g.r]);
      const ys = things ? things.map((i) => a.y[i]!) : a.groups.filter((g) => g.size >= 40).flatMap((g) => [g.y - g.r, g.y + g.r]);
      if (!all.length) return;
      const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      // The names need room beside the dots, and the key covers the lower edge.
      const [side, below] = [things ? 130 : 20, c.clientWidth < 700 ? 110 : 56];
      const zoom = Math.min(1.2, (c.clientWidth - side) / (x1 - x0 + 40), (c.clientHeight - below - 30) / (y1 - y0 + 40));
      travel({ x: (x0 + x1) / 2, y: (y0 + y1) / 2 + (below - 30) / 2 / zoom, zoom });
    },
    [a, travel],
  );

  useEffect(() => {
    if (!a || !canvas.current) return;
    tools.current = painter(canvas.current, a);
    if (!tools.current) setError("This browser cannot draw the map, because it has no WebGL 2. The search and the pictures of each thing still work.");
  }, [a]);
  useEffect(() => {
    tools.current?.paint(theme, byDepth);
    draw();
  }, [a, byDepth, draw, theme]);
  useEffect(() => {
    if (!a) return;
    const pairs: [number, number][] = [];
    let around: number[] = [];
    if (way) way.forEach((s, i) => pairs.push([i ? way[i - 1]!.to : from!, s.to]));
    else if (from !== undefined) {
      around = core.around(from, AROUND).map((s) => s.thing);
      for (const t of around) if (t !== from) pairs.push([from, t]);
    }
    tools.current?.hold([...held, ...around], pairs);
    if (from === undefined) fit();
    else fit(way ? held : around);
  }, [a, core, fit, from, held, way]);
  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    const seen = new ResizeObserver(draw);
    seen.observe(c);
    return () => seen.disconnect();
  }, [draw]);

  const zoom = useCallback(
    (by: number, px?: number, py?: number) => {
      const c = canvas.current;
      if (!c) return;
      cancelAnimationFrame(trip.current);
      const v = view.current;
      const [dx, dy] = [(px ?? c.clientWidth / 2) - c.clientWidth / 2, (py ?? c.clientHeight / 2) - c.clientHeight / 2];
      const next = Math.min(6, Math.max(0.015, v.zoom * by));
      view.current = { x: v.x + dx / v.zoom - dx / next, y: v.y + dy / v.zoom - dy / next, zoom: next };
      draw();
    },
    [draw],
  );
  // React listens to the wheel passively, and the page must not scroll.
  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    const turn = (e: WheelEvent) => {
      e.preventDefault();
      const box = c.getBoundingClientRect();
      zoom(Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0016)), e.clientX - box.left, e.clientY - box.top);
    };
    c.addEventListener("wheel", turn, { passive: false });
    return () => c.removeEventListener("wheel", turn);
  }, [zoom]);

  const find = (px: number, py: number) => {
    const c = canvas.current;
    if (!a || !c) return -1;
    const v = view.current;
    const [x, y] = [v.x + (px - c.clientWidth / 2) / v.zoom, v.y + (py - c.clientHeight / 2) / v.zoom];
    let best = -1;
    let least = Infinity;
    for (let i = 0; i < a.n; i++) {
      const d = Math.hypot(a.x[i]! - x, a.y[i]! - y) - a.r[i]!;
      if (d < least) [best, least] = [i, d];
    }
    return least * v.zoom < 7 ? best : -1;
  };
  const fingers = useRef(new Map<number, [number, number]>());
  const moved = useRef(0);
  const place_ = (e: React.PointerEvent) => {
    const box = e.currentTarget.getBoundingClientRect();
    return [e.clientX - box.left, e.clientY - box.top] as [number, number];
  };
  const down = (e: React.PointerEvent) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    cancelAnimationFrame(trip.current);
    fingers.current.set(e.pointerId, place_(e));
    moved.current = 0;
  };
  const move = (e: React.PointerEvent) => {
    const now = place_(e);
    const old = fingers.current.get(e.pointerId);
    if (!old) {
      const i = find(...now);
      setHover(i < 0 ? null : { i, x: now[0], y: now[1] });
      return;
    }
    const other = [...fingers.current].find(([id]) => id !== e.pointerId)?.[1];
    moved.current += Math.hypot(now[0] - old[0], now[1] - old[1]);
    if (other) {
      const far = (p: [number, number]) => Math.max(1, Math.hypot(p[0] - other[0], p[1] - other[1]));
      zoom(far(now) / far(old), other[0], other[1]);
    } else {
      const v = view.current;
      view.current = { ...v, x: v.x - (now[0] - old[0]) / v.zoom, y: v.y - (now[1] - old[1]) / v.zoom };
      draw();
    }
    fingers.current.set(e.pointerId, now);
    if (moved.current > 4) setHover(null);
  };
  const up = (e: React.PointerEvent) => {
    fingers.current.delete(e.pointerId);
    if (!a || moved.current > 4 || e.type !== "pointerup") return;
    const i = find(...place_(e));
    if (i >= 0) location.hash = mapLink(a.things[i]![0]);
  };

  const ink = theme.inks;
  const hasOpen = useMemo(() => a?.flags.some((f) => f & OPEN), [a]);
  const more = a && from !== undefined ? page(a, from) : null;
  return (
    <main className="map">
      <div className="sky">
        <canvas
          ref={canvas}
          role="img"
          aria-label="Map of the library. Each dot is a theorem, a definition, a simulation or a concept, and things that use each other lie close together."
          onPointerDown={down}
          onPointerMove={move}
          onPointerUp={up}
          onPointerCancel={up}
          onPointerLeave={() => setHover(null)}
          style={{ cursor: hover ? "pointer" : "grab" }}
        />
        <div className="names" aria-hidden="true">
          {named.map((l) => (
            <span key={`${l.text}${Math.round(l.x)}`} className={l.group ? "group" : undefined} style={{ transform: `translate(${l.x}px, ${l.y}px) translate(-50%, -50%)` }}>
              {l.text}
            </span>
          ))}
          {a && hover && (
            <span className="tip" style={{ transform: `translate(${hover.x}px, ${hover.y - 24}px) translate(-50%, -50%)` }}>
              {title(a, hover.i)}
            </span>
          )}
        </div>
        <div className="zooms">
          <button type="button" className="plain" aria-label="Zoom in" onClick={() => zoom(1.5)}>
            +
          </button>
          <button type="button" className="plain" aria-label="Zoom out" onClick={() => zoom(1 / 1.5)}>
            −
          </button>
          <button type="button" className="plain" onClick={() => fit()}>
            Show all
          </button>
        </div>
        <div className="legend key">
          {byDepth ? (
            <span>
              <i className="ramp" style={{ background: theme.dark ? "linear-gradient(90deg, #28324a, #b9ccff)" : "linear-gradient(90deg, #bccbf5, #10318f)" }} /> Stands on few others, to stands on a long chain
            </span>
          ) : (
            [
              [ink.primary, "Theorem or definition"],
              [ink.secondary, "Simulation"],
              [ink.tertiary, "Concept"],
              [ink.muted, "Note in a file"],
              ...(hasOpen ? [[ink.warm, "Proof not complete"]] : []),
            ].map(([c, text]) => (
              <span key={text}>
                <i style={{ background: c }} /> {text}
              </span>
            ))
          )}
          <button type="button" className="quiet" aria-pressed={byDepth} onClick={() => setByDepth(!byDepth)}>
            {byDepth ? "Colour by kind" : "Colour by depth"}
          </button>
        </div>
        {!a && !error && <p className="muted wait">Opening the map.</p>}
      </div>
      <aside>
        <a href="#" aria-label="GrandPhysics, all scenes">
          <img src={logo} alt="" className="logo" width="152" height="28" />
        </a>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {a && <Finder a={a} label="Find a thing" pick={(i) => (location.hash = mapLink(a.things[i]![0]))} />}
        {a && from === undefined && (
          <>
            <h1>How physics hangs together</h1>
            {place && <p className="error">Nothing on the map is called {place}.</p>}
            <p className="muted">
              Each dot is one of {a.n.toLocaleString("en")} theorems, definitions, concepts and simulations. What uses each other lies close together, and what many others use is larger.
            </p>
            <p className="muted">Choose a dot to see what is around it. Drag to move, and scroll to come closer.</p>
            <section>
              <h2>Start here</h2>
              <ul className="steps">
                {["scene:simple-pendulum", "concept:entropy", "concept:black-holes", "scene:hydrogen"]
                  .filter((id) => a.index.has(id))
                  .map((id) => (
                    <li key={id}>
                      <a href={mapLink(id)}>{title(a, a.index.get(id)!)}</a>
                    </li>
                  ))}
                {a.index.has("scene:simple-pendulum") && a.index.has("scene:hydrogen") && (
                  <li>
                    <a href={mapLink("scene:simple-pendulum", "scene:hydrogen")}>The way from a pendulum to the hydrogen atom</a>
                  </li>
                )}
              </ul>
            </section>
          </>
        )}
        {a && from !== undefined && (
          <>
            <div>
              <p className="muted small">{WORDS[kind(a, from)]}</p>
              <h1>{broken(title(a, from))}</h1>
              <p className="links">
                {more && <a href={more.href}>{more.text}</a>}
                <a href="#map">The whole map</a>
              </p>
            </div>
            {to === undefined ? (
              <section>
                <h2>Around it</h2>
                <Around a={a} core={core} at={from} theme={theme} />
                <p className="muted small">These are the closest things, by all links of the library. Choose one to go there.</p>
              </section>
            ) : (
              <section>
                <h2>The way to {title(a, to)}</h2>
                {way ? (
                  <ol className="steps">
                    <li>
                      <a href={mapLink(a.things[from]![0])}>{title(a, from)}</a>
                    </li>
                    {way.map((s) => (
                      <li key={s.to}>
                        <small>{a.relations[s.relation]?.[s.forward ? 0 : 1]}</small>
                        <a href={mapLink(a.things[s.to]![0])}>{broken(title(a, s.to))}</a>
                      </li>
                    ))}
                  </ol>
                ) : (
                  <p className="muted">Nothing in the library connects the two.</p>
                )}
              </section>
            )}
            <section>
              <h2>How is it connected to something else?</h2>
              <Finder a={a} label="Find the way to" pick={(i) => (location.hash = mapLink(a.things[from]![0], a.things[i]![0]))} />
            </section>
          </>
        )}
      </aside>
    </main>
  );
}
