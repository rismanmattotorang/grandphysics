// Draws the map: tens of thousands of points and links with WebGL2, and words, chosen links and the view around one
// thing on a flat canvas above it. Hovering, choosing, the lit neighborhood, labels that never overlap and the view
// around a thing follow `drawGraph` in nafs-web/assets/app.js of Nafs-Aql (Apache-2.0, see NOTICE.md).

import { type Atlas, CONCEPT, DECLARATION, SCENE, colors, kind, links, minor, open, short } from "./atlas";
import type { Place } from "./core";
import type { Theme } from "./theme";

export type Show = "groups" | "depth" | "open";

/** A way between two things, as the things on it. */
export interface Scope {
  chosen: number | null;
  path: number[];
  around: Place[] | null;
}

const SPOT = `#version 300 es
layout(location=0) in vec2 at; layout(location=1) in float radius; layout(location=2) in vec4 ink;
uniform vec3 view; uniform vec2 size; uniform float ratio, least;
out vec4 color;
void main() {
  gl_Position = vec4((at - view.xy) * view.z / size * vec2(2.0, -2.0), 0.0, 1.0);
  gl_PointSize = max(2.0 * radius * view.z, least) * ratio + 1.0;
  color = ink;
}`;
const DOT = `#version 300 es
precision mediump float; in vec4 color; out vec4 o;
void main() {
  float d = length(gl_PointCoord - 0.5) * 2.0, w = fwidth(d);
  float a = color.a * (1.0 - smoothstep(1.0 - 1.5 * w, 1.0, d));
  if (a < 0.01) discard;
  o = vec4(color.rgb * a, a);
}`;
const TIE = `#version 300 es
layout(location=0) in vec2 at; layout(location=2) in vec4 ink;
uniform vec3 view; uniform vec2 size; uniform float strength;
out vec4 color;
void main() {
  gl_Position = vec4((at - view.xy) * view.z / size * vec2(2.0, -2.0), 0.0, 1.0);
  color = vec4(ink.rgb, strength * ink.a);
}`;
const HAIR = `#version 300 es
precision mediump float; in vec4 color; out vec4 o;
void main() { o = vec4(color.rgb * color.a, color.a); }`;

const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

interface Painter {
  paint(ink: Uint8Array): void;
  draw(view: [number, number, number], width: number, height: number, ratio: number): void;
}

function program(gl: WebGL2RenderingContext, vertex: string, fragment: string): WebGLProgram {
  const p = gl.createProgram();
  for (const [kind, text] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const s = gl.createShader(kind)!;
    gl.shaderSource(s, text);
    gl.compileShader(s);
    gl.attachShader(p, s);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? "The map shader does not link.");
  return p;
}

function webgl(canvas: HTMLCanvasElement, a: Atlas, rank: Uint32Array): Painter | null {
  const gl = canvas.getContext("webgl2", { antialias: false, premultipliedAlpha: true });
  if (!gl) return null;
  const spots = program(gl, SPOT, DOT);
  const ties = program(gl, TIE, HAIR);
  const fill = (data: BufferSource, use: number) => {
    const b = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, b);
    gl.bufferData(gl.ARRAY_BUFFER, data, use);
    return b;
  };
  // Small things first, so that heavy ones are drawn over them.
  const at = new Float32Array(3 * a.n);
  rank.forEach((i, k) => at.set([a.x[i]!, a.y[i]!, a.r[i]!], 3 * (a.n - 1 - k)));
  const spotArray = gl.createVertexArray();
  gl.bindVertexArray(spotArray);
  fill(at, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 12, 0);
  gl.enableVertexAttribArray(1);
  gl.vertexAttribPointer(1, 1, gl.FLOAT, false, 12, 8);
  const spotInk = fill(new Uint8Array(4 * a.n), gl.DYNAMIC_DRAW);
  gl.enableVertexAttribArray(2);
  gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, 0, 0);

  const m = a.to.length;
  const ends = new Float32Array(4 * m);
  for (let i = 0; i < a.n; i++) {
    for (let l = a.first[i]!; l < a.first[i + 1]!; l++) ends.set([a.x[i]!, a.y[i]!, a.x[a.to[l]!]!, a.y[a.to[l]!]!], 4 * l);
  }
  const tieArray = gl.createVertexArray();
  gl.bindVertexArray(tieArray);
  fill(ends, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const tieInk = fill(new Uint8Array(8 * m), gl.DYNAMIC_DRAW);
  gl.enableVertexAttribArray(2);
  gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, 0, 0);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

  const set = (p: WebGLProgram, view: [number, number, number], w: number, h: number) => {
    gl.useProgram(p);
    gl.uniform3f(gl.getUniformLocation(p, "view"), ...view);
    gl.uniform2f(gl.getUniformLocation(p, "size"), w, h);
  };
  return {
    paint(ink) {
      const sorted = new Uint8Array(4 * a.n);
      rank.forEach((i, k) => sorted.set(ink.subarray(4 * i, 4 * i + 4), 4 * (a.n - 1 - k)));
      gl.bindBuffer(gl.ARRAY_BUFFER, spotInk);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, sorted);
      const both = new Uint8Array(8 * m);
      for (let i = 0; i < a.n; i++) {
        const own = ink.subarray(4 * i, 4 * i + 4);
        for (let l = a.first[i]!; l < a.first[i + 1]!; l++) {
          both.set(own, 8 * l);
          both.set(own, 8 * l + 4);
        }
      }
      gl.bindBuffer(gl.ARRAY_BUFFER, tieInk);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, both);
    },
    draw(view, w, h, ratio) {
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      // Links of the whole library are a haze. They get clearer where few of them are in view.
      set(ties, view, w, h);
      gl.uniform1f(gl.getUniformLocation(ties, "strength"), Math.min(0.28, 0.035 + 0.09 * view[2]));
      gl.bindVertexArray(tieArray);
      gl.drawArrays(gl.LINES, 0, 2 * m);
      set(spots, view, w, h);
      gl.uniform1f(gl.getUniformLocation(spots, "ratio"), ratio);
      gl.uniform1f(gl.getUniformLocation(spots, "least"), 1.6);
      gl.bindVertexArray(spotArray);
      gl.drawArrays(gl.POINTS, 0, a.n);
    },
  };
}

/** Without WebGL2: points only. */
function plain(canvas: HTMLCanvasElement, a: Atlas): Painter {
  const c = canvas.getContext("2d")!;
  let ink = new Uint8Array(4 * a.n);
  return {
    paint: (i) => {
      ink = i.slice();
    },
    draw([cx, cy, s], w, h, ratio) {
      c.setTransform(ratio, 0, 0, ratio, 0, 0);
      c.clearRect(0, 0, w, h);
      for (let i = 0; i < a.n; i++) {
        const [x, y, r] = [(a.x[i]! - cx) * s + w / 2, (a.y[i]! - cy) * s + h / 2, Math.max(0.8, a.r[i]! * s)];
        if (x < -r || y < -r || x > w + r || y > h + r) continue;
        c.fillStyle = `rgb(${ink[4 * i]} ${ink[4 * i + 1]} ${ink[4 * i + 2]} / ${ink[4 * i + 3]! / 255})`;
        c.fillRect(x - r, y - r, 2 * r, 2 * r);
      }
    },
  };
}

export class MapView {
  /** What somebody pointed at, and whether twice. */
  onChoose: (thing: number | null, twice: boolean) => void = () => {};
  private readonly painter: Painter;
  private readonly rank: Uint32Array;
  private readonly tint: Uint8Array;
  private readonly c: CanvasRenderingContext2D;
  /** The point in the middle, and pixels for each unit. */
  private view: [number, number, number] = [0, 0, 1];
  private width = 1;
  private height = 1;
  private scope: Scope = { chosen: null, path: [], around: null };
  private show: Show = "groups";
  private hover: number | null = null;
  private lit = new Set<number>();
  private waiting = 0;
  private moving = 0;
  private placed = new Map<number, Place>();
  private readonly size: ResizeObserver;

  constructor(
    private readonly back: HTMLCanvasElement,
    private readonly front: HTMLCanvasElement,
    private readonly a: Atlas,
    private theme: Theme,
  ) {
    this.rank = Uint32Array.from({ length: a.n }, (_, i) => i).sort((p, q) => a.r[q]! - a.r[p]! || p - q);
    this.tint = colors(a.words.groups);
    this.painter = webgl(back, a, this.rank) ?? plain(back, a);
    this.c = front.getContext("2d")!;
    this.paint();
    this.size = new ResizeObserver(() => this.resize());
    this.size.observe(front);
    this.resize();
    this.fit(false);
    this.listen();
  }

  destroy() {
    this.size.disconnect();
    cancelAnimationFrame(this.waiting);
    cancelAnimationFrame(this.moving);
  }

  setTheme(theme: Theme) {
    this.theme = theme;
    this.paint();
  }

  setShow(show: Show) {
    this.show = show;
    this.paint();
  }

  setScope(scope: Scope) {
    const was = this.scope;
    this.scope = scope;
    this.placed = new Map(scope.around?.map((p) => [p.thing, p]));
    this.back.style.visibility = scope.around ? "hidden" : "visible";
    this.light();
    if (scope.around) {
      if (scope.around !== was.around) this.fit(false);
    } else if (was.around) this.fit(false);
    if (!scope.around && scope.path.length) this.frame(scope.path, 160);
    else if (!scope.around && scope.chosen !== null && scope.chosen !== was.chosen) this.reveal(scope.chosen);
    this.draw();
  }

  /** Shows everything there is. */
  fit(smooth = true) {
    if (this.scope.around) this.frame(null, 90, smooth);
    else this.go([0, 0, (0.96 * Math.min(this.width, this.height)) / (2 * this.a.reach)], smooth);
  }

  zoom(by: number, x = this.width / 2, y = this.height / 2, smooth = false) {
    const [cx, cy, s] = this.view;
    const least = this.scope.around ? 0.1 : (0.5 * Math.min(this.width, this.height)) / (2 * this.a.reach);
    const t = Math.min(8, Math.max(least, s * by));
    // The point under the hand stays there.
    const [px, py] = [cx + (x - this.width / 2) / s, cy + (y - this.height / 2) / s];
    this.go([px - (x - this.width / 2) / t, py - (y - this.height / 2) / t, t], smooth);
  }

  // ---- places ----

  private at(i: number): [number, number, number] {
    const p = this.placed.get(i);
    return p ? [p.x, p.y, p.r] : [this.a.x[i]!, this.a.y[i]!, this.a.r[i]!];
  }

  private screen(i: number): [number, number, number] {
    const [x, y, r] = this.at(i);
    const [cx, cy, s] = this.view;
    return [(x - cx) * s + this.width / 2, (y - cy) * s + this.height / 2, this.scope.around ? r * Math.min(1.6, Math.max(0.5, s)) : Math.max(0.8, r * s)];
  }

  private frame(things: number[] | null, room: number, smooth = true) {
    const all = (things ?? [...this.placed.keys()]).map((i) => this.at(i));
    if (!all.length) return;
    const [x0, x1] = [Math.min(...all.map((p) => p[0])), Math.max(...all.map((p) => p[0]))];
    const [y0, y1] = [Math.min(...all.map((p) => p[1])), Math.max(...all.map((p) => p[1]))];
    const s = Math.min((this.width - 2 * room) / Math.max(1, x1 - x0), (this.height - room) / Math.max(1, y1 - y0), 1.8);
    this.go([(x0 + x1) / 2, (y0 + y1) / 2, Math.max(s, 0.01)], smooth);
  }

  private reveal(i: number) {
    const [x, y] = this.screen(i);
    const inside = x > 40 && y > 40 && x < this.width - 40 && y < this.height - 40;
    if (inside && this.view[2] > 0.25) return;
    this.go([this.a.x[i]!, this.a.y[i]!, Math.max(0.5, this.view[2])], true);
  }

  private go(to: [number, number, number], smooth: boolean) {
    cancelAnimationFrame(this.moving);
    if (!smooth || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      this.view = to;
      this.draw();
      return;
    }
    const from = this.view;
    const began = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - began) / 450);
      const k = 1 - (1 - t) ** 3;
      const s = from[2] * (to[2] / from[2]) ** k;
      // While the scale changes, the middle moves so that the goal comes closer on the screen all the time.
      const w = to[2] === from[2] ? k : (1 / from[2] - 1 / s) / (1 / from[2] - 1 / to[2]);
      this.view = [from[0] + (to[0] - from[0]) * w, from[1] + (to[1] - from[1]) * w, s];
      this.render();
      if (t < 1) this.moving = requestAnimationFrame(step);
    };
    this.moving = requestAnimationFrame(step);
  }

  private resize() {
    const ratio = devicePixelRatio || 1;
    const box = this.front.getBoundingClientRect();
    const first = this.width === 1;
    [this.width, this.height] = [Math.max(1, box.width), Math.max(1, box.height)];
    for (const c of [this.back, this.front]) {
      c.width = Math.round(this.width * ratio);
      c.height = Math.round(this.height * ratio);
    }
    if (first) this.fit(false);
    else this.draw();
  }

  // ---- color and light ----

  private ink(i: number): string {
    const { inks } = this.theme;
    if (kind(this.a, i) === SCENE) return inks.text;
    return [inks.primary, inks.secondary, inks.tertiary, inks.warm][this.tint[this.a.group[i]!]!]!;
  }

  /** The color of every point, from what is shown and what is lit. */
  private paint() {
    const { a, theme } = this;
    const out = new Uint8Array(4 * a.n);
    const [low, high, quiet] = [rgb(theme.inks.faint), rgb(theme.inks.primary), rgb(theme.inks.muted)];
    const warm = rgb(theme.inks.secondary);
    const inks = new Map<string, number[]>();
    let deepest = 1;
    for (const d of a.depth) deepest = Math.max(deepest, d);
    for (let i = 0; i < a.n; i++) {
      let c: number[];
      let alpha = minor(a, i) ? 130 : 225;
      if (this.show === "depth") {
        const t = Math.sqrt(a.depth[i]! / deepest);
        c = low.map((l, k) => l + (high[k]! - l) * (0.25 + 0.75 * t));
      } else if (this.show === "open") {
        c = open(a, i) ? warm : quiet;
        alpha = open(a, i) ? 255 : 70;
      } else {
        const ink = this.ink(i);
        c = inks.get(ink) ?? rgb(ink);
        inks.set(ink, c);
      }
      if (this.lit.size && !this.lit.has(i)) alpha *= 0.16;
      out.set([c[0]!, c[1]!, c[2]!, alpha], 4 * i);
    }
    this.painter.paint(out);
    this.draw();
  }

  /** What stays bright: the chosen thing and its neighbors, or a way. */
  private light() {
    const { chosen, path, around } = this.scope;
    const lit = new Set<number>(path);
    if (!path.length && chosen !== null) {
      lit.add(chosen);
      for (const l of links(this.a, chosen)) lit.add(l.other);
    }
    const same = lit.size === this.lit.size && [...lit].every((i) => this.lit.has(i));
    this.lit = lit;
    if (!same && !around) this.paint();
  }

  // ---- drawing ----

  private draw() {
    cancelAnimationFrame(this.waiting);
    this.waiting = requestAnimationFrame(() => this.render());
  }

  private render() {
    const ratio = devicePixelRatio || 1;
    const c = this.c;
    c.setTransform(ratio, 0, 0, ratio, 0, 0);
    c.clearRect(0, 0, this.width, this.height);
    if (this.scope.around) this.renderAround();
    else {
      this.painter.draw(this.view, this.width, this.height, ratio);
      this.renderWords();
    }
  }

  private line(from: number, to: number, ink: string, width: number, word = "", told = true) {
    const c = this.c;
    const [x1, y1] = this.screen(from);
    const [x2, y2, r2] = this.screen(to);
    const d = Math.hypot(x2 - x1, y2 - y1) || 1;
    const bend = Math.min(26, d * 0.12);
    const [mx, my] = [(x1 + x2) / 2 - ((y2 - y1) / d) * bend, (y1 + y2) / 2 + ((x2 - x1) / d) * bend];
    c.strokeStyle = ink;
    c.lineWidth = width;
    c.beginPath();
    c.moveTo(x1, y1);
    c.quadraticCurveTo(mx, my, x2, y2);
    c.stroke();
    if (!word) return;
    // The head of an arrow where the line meets the circle.
    const turn = Math.atan2(y2 - my, x2 - mx);
    const [hx, hy] = [x2 - Math.cos(turn) * (r2 + 2), y2 - Math.sin(turn) * (r2 + 2)];
    c.fillStyle = ink;
    c.beginPath();
    c.moveTo(hx, hy);
    for (const s of [0.42, -0.42]) c.lineTo(hx - 8 * Math.cos(turn + s), hy - 8 * Math.sin(turn + s));
    c.fill();
    if (told && d > 110) this.write(word, (x1 + 2 * mx + x2) / 4, (y1 + 2 * my + y2) / 4, 11, this.theme.inks.muted, "center");
  }

  /** Words with a rim in the color of the ground, so that they can be read over points. */
  private write(text: string, x: number, y: number, size: number, ink: string, align: CanvasTextAlign = "left", bold = false) {
    const c = this.c;
    c.font = `${bold ? 600 : 400} ${size}px "IBM Plex Sans", system-ui, sans-serif`;
    c.textAlign = align;
    c.textBaseline = "middle";
    c.lineJoin = "round";
    c.lineWidth = size / 3.2;
    c.strokeStyle = this.theme.dark ? "#0d1426" : "#fbfcfe";
    c.strokeText(text, x, y);
    c.fillStyle = ink;
    c.fillText(text, x, y);
  }

  private renderWords() {
    const { a, theme, scope } = this;
    const s = this.view[2];
    const boxes: [number, number, number, number][] = [];
    const free = (x: number, y: number, w: number, h: number) => {
      if (x < 2 || y < 2 || x + w > this.width - 2 || y + h > this.height - 2) return false;
      if (boxes.some((b) => x < b[0] + b[2] && b[0] < x + w && y < b[1] + b[3] && b[1] < y + h)) return false;
      boxes.push([x, y, w, h]);
      return true;
    };
    const name = (i: number, must: boolean, bold = false) => {
      const [x, y, r] = this.screen(i);
      const text = short(a, i);
      this.c.font = `${bold ? 600 : 400} 12px "IBM Plex Sans", system-ui, sans-serif`;
      const w = this.c.measureText(text).width;
      const side = x + r + (must ? 9 : 4);
      if (free(side, y - 8, w, 16) || must) this.write(text, side, y, 12, theme.inks.text, "left", bold);
    };
    const ring = (i: number) => {
      const [x, y, r] = this.screen(i);
      this.c.strokeStyle = theme.inks.text;
      this.c.lineWidth = 2;
      this.c.beginPath();
      this.c.arc(x, y, r + 4, 0, 7);
      this.c.stroke();
    };
    if (scope.path.length) {
      scope.path.slice(1).forEach((to, k) => this.line(scope.path[k]!, to, theme.inks.text, 2));
      scope.path.forEach(ring);
      const ends = [scope.path[0]!, scope.path[scope.path.length - 1]!];
      ends.forEach((i) => name(i, true, true));
      scope.path.slice(1, -1).forEach((i) => name(i, false));
    } else if (scope.chosen !== null) {
      const near = links(a, scope.chosen).sort((p, q) => a.r[q.other]! - a.r[p.other]!);
      for (const l of near.slice(0, 400)) this.line(l.forward ? scope.chosen : l.other, l.forward ? l.other : scope.chosen, theme.inks.muted, 1);
      ring(scope.chosen);
      name(scope.chosen, true, true);
      near.slice(0, 40).forEach((l) => name(l.other, false));
    }
    if (this.hover !== null && this.hover !== scope.chosen) {
      ring(this.hover);
      name(this.hover, true, true);
    }
    const lit = this.lit.size > 0;
    if (!lit) {
      for (const g of a.words.groups) {
        const size = Math.min(20, 10.5 + Math.sqrt(g.size) / 7);
        if (g.r * s < 26 || g.r * s > 1.2 * this.width) continue;
        this.c.font = `600 ${size}px "IBM Plex Sans", system-ui, sans-serif`;
        const w = this.c.measureText(g.name).width;
        const [x, y] = [(g.x - this.view[0]) * s + this.width / 2, (g.y - this.view[1]) * s + this.height / 2];
        if (free(x - w / 2 - 4, y - size / 2 - 3, w + 8, size + 6)) this.write(g.name, x, y, size, theme.inks.text, "center", true);
      }
    }
    // The heaviest things get their names first, when they are large enough to point at.
    let written = 0;
    for (const i of this.rank) {
      if (a.r[i]! * s < 3.2 || written >= 70) break;
      if (lit && !this.lit.has(i)) continue;
      const [x, y] = this.screen(i);
      if (x < 0 || y < 0 || x > this.width || y > this.height) continue;
      name(i, false);
      written++;
    }
  }

  private renderAround() {
    const { a, theme, scope } = this;
    const c = this.c;
    const things = [...this.placed.keys()];
    const focus = this.hover ?? scope.chosen;
    const near = new Set<number>();
    const all: [number, number, number][] = [];
    for (const i of things) {
      for (const l of links(a, i)) {
        if (!l.forward || !this.placed.has(l.other)) continue;
        all.push([i, l.other, l.relation]);
        if (i === focus) near.add(l.other);
        if (l.other === focus) near.add(i);
      }
    }
    for (const [from, to] of all) this.line(from, to, theme.inks.faint, 1.2);
    // With many links, their words would only cover each other.
    const few = near.size <= 14;
    for (const [from, to, r] of all) if (from === focus || to === focus) this.line(from, to, theme.inks.muted, 1.6, a.words.relations[r]![0], few);
    const boxes: [number, number, number, number][] = [];
    for (const i of things) {
      const [x, y, r] = this.screen(i);
      c.globalAlpha = focus === null || i === focus || near.has(i) ? 1 : 0.45;
      c.fillStyle = this.ink(i);
      c.beginPath();
      // A scene is a square and a concept a diamond, so that color is never the only sign.
      if (kind(a, i) === SCENE) c.rect(x - 0.9 * r, y - 0.9 * r, 1.8 * r, 1.8 * r);
      else if (kind(a, i) === CONCEPT) {
        c.moveTo(x, y - 1.25 * r);
        for (const [u, v] of [[1.25, 0], [0, 1.25], [-1.25, 0]] as const) c.lineTo(x + u * r, y + v * r);
      } else c.arc(x, y, r, 0, 7);
      c.fill();
      if (i === scope.chosen || i === this.hover) {
        c.strokeStyle = theme.inks.text;
        c.lineWidth = 2;
        c.beginPath();
        c.arc(x, y, r + 5, 0, 7);
        c.stroke();
      }
      boxes.push([x - r, y - r, 2 * r, 2 * r]);
    }
    c.globalAlpha = 1;
    const order = [...things].sort((p, q) => Number(q === focus) - Number(p === focus) || Number(near.has(q)) - Number(near.has(p)) || this.at(q)[2] - this.at(p)[2]);
    for (const i of order) {
      const [x, y, r] = this.screen(i);
      const text = short(a, i);
      const must = i === focus || i === scope.chosen;
      c.font = `${must ? 600 : 400} 12.5px "IBM Plex Sans", system-ui, sans-serif`;
      const w = c.measureText(text).width;
      const spots: [number, number][] = [[x + r + 5, y - 8], [x - r - 5 - w, y - 8], [x - w / 2, y + r + 4], [x - w / 2, y - r - 20]];
      const fits = ([u, v]: [number, number]) => !boxes.some((b) => u < b[0] + b[2] && b[0] < u + w && v < b[1] + b[3] && b[1] < v + 16);
      const at = spots.find(fits) ?? (must ? spots[0] : undefined);
      if (!at) continue;
      boxes.push([...at, w, 16]);
      c.globalAlpha = focus === null || must || near.has(i) ? 1 : 0.7;
      this.write(text, at[0], at[1] + 8, 12.5, theme.inks.text, "left", must);
      c.globalAlpha = 1;
    }
  }

  // ---- hands ----

  private under(x: number, y: number, most = 10): number | null {
    let [best, far] = [null as number | null, Infinity];
    const things = this.scope.around ? this.placed.keys() : Array.from({ length: this.a.n }, (_, i) => i);
    const [cx, cy, s] = this.view;
    const [px, py] = [cx + (x - this.width / 2) / s, cy + (y - this.height / 2) / s];
    for (const i of things) {
      const [u, v, r] = this.at(i);
      // The distance from the rim, in pixels. Lit things win over dark ones.
      const d = Math.hypot(u - px, v - py) * s - r * s;
      if (d < Math.min(most, far) && !(this.lit.size && !this.scope.around && !this.lit.has(i) && d > 0)) [best, far] = [i, d];
    }
    return best;
  }

  private listen() {
    const el = this.front;
    const hands = new Map<number, [number, number]>();
    let moved = false;
    let last = { thing: -1, time: 0 };
    const place = (e: PointerEvent | WheelEvent): [number, number] => {
      const b = el.getBoundingClientRect();
      return [e.clientX - b.left, e.clientY - b.top];
    };
    el.addEventListener("wheel", (e) => {
      e.preventDefault();
      cancelAnimationFrame(this.moving);
      this.zoom(Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : e.deltaMode ? 0.05 : 0.0016)), ...place(e));
    }, { passive: false });
    el.addEventListener("pointerdown", (e) => {
      if (e.button) return;
      el.setPointerCapture(e.pointerId);
      hands.set(e.pointerId, place(e));
      if (hands.size === 1) moved = false;
      cancelAnimationFrame(this.moving);
    });
    el.addEventListener("pointermove", (e) => {
      const now = place(e);
      const was = hands.get(e.pointerId);
      if (!was) {
        if (e.pointerType === "touch") return;
        const over = this.under(...now);
        el.style.cursor = over === null ? "grab" : "pointer";
        if (over !== this.hover) {
          this.hover = over;
          this.draw();
        }
        return;
      }
      if (!moved && Math.hypot(now[0] - was[0], now[1] - was[1]) < 4) return;
      moved = true;
      const other = [...hands].find(([id]) => id !== e.pointerId)?.[1];
      hands.set(e.pointerId, now);
      if (other) {
        const grow = Math.hypot(now[0] - other[0], now[1] - other[1]) / Math.max(20, Math.hypot(was[0] - other[0], was[1] - other[1]));
        this.zoom(grow, (now[0] + other[0]) / 2, (now[1] + other[1]) / 2);
      } else {
        const s = this.view[2];
        this.view = [this.view[0] - (now[0] - was[0]) / s, this.view[1] - (now[1] - was[1]) / s, s];
        this.draw();
      }
    });
    const up = (e: PointerEvent) => {
      if (!hands.delete(e.pointerId) || moved || e.type === "pointercancel") return;
      const thing = this.under(...place(e), e.pointerType === "touch" ? 22 : 10);
      const twice = thing !== null && thing === last.thing && e.timeStamp - last.time < 400;
      last = { thing: thing ?? -1, time: twice ? 0 : e.timeStamp };
      this.onChoose(thing, twice);
    };
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
    el.addEventListener("pointerleave", () => {
      this.hover = null;
      this.draw();
    });
    el.addEventListener("keydown", (e) => {
      const step = 60 / this.view[2];
      const by: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
      const move = by[e.key];
      if (move) this.go([this.view[0] + move[0], this.view[1] + move[1], this.view[2]], false);
      else if (e.key === "+" || e.key === "=") this.zoom(1.3, undefined, undefined, true);
      else if (e.key === "-") this.zoom(1 / 1.3, undefined, undefined, true);
      else if (e.key === "0") this.fit();
      else if (e.key === "Escape") this.onChoose(null, false);
      else return;
      e.preventDefault();
    });
  }
}

export { DECLARATION };
