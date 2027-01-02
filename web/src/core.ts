// The physics core, compiled from Rust. Types mirror `gp-scene`.

export type Point = [number, number];
export type Ink = "primary" | "secondary" | "tertiary" | "warm" | "muted" | "faint" | "text";

export interface Param {
  id: string;
  symbol: string;
  label: string;
  unit: string;
  min: number;
  max: number;
  step: number;
  default: number;
  options?: string[];
}

export interface LeanRef {
  name: string;
  role: "defines" | "checks";
  note: string;
}

export interface Spec {
  id: string;
  title: string;
  domain: string;
  idea: string;
  explore: string[];
  equation: string;
  duration: number;
  params: Param[];
  lean: LeanRef[];
  challenge?: Challenge;
}

/** A question to answer before the run. The simulator decides which option is right. */
export interface Challenge {
  ask: string;
  from: Params;
  to: Params;
  reading: string;
  at: number;
  options: { text: string }[];
  why: string;
}

export interface Verdict {
  before: number;
  after: number;
  unit: string;
  right: number;
}

export interface Readout {
  label: string;
  value: number;
  unit: string;
}

export type Prim =
  | { k: "line"; pts: Point[]; ink: Ink; w: number; dash?: boolean }
  | { k: "area"; pts: Point[]; ink: Ink; alpha: number }
  | { k: "disc"; c: Point; r: number; ink: Ink }
  | { k: "dots"; pts: Point[]; r: number; ink: Ink }
  | { k: "arrow"; from: Point; to: Point; ink: Ink; w: number }
  | { k: "label"; at: Point; text: string; ink: Ink }
  | { k: "field"; rect: [number, number, number, number]; nx: number; v: number[]; inks: [Ink, Ink] };

export interface Panel {
  title: string;
  view: [number, number, number, number];
  equal: boolean;
  axes: [string, string] | null;
  prims: Prim[];
}

export interface Frame {
  t: number;
  panels: Panel[];
  readouts: Readout[];
  cloud?: [number, number, number][];
}

export interface Chart {
  title: string;
  x: string;
  y: string;
  series: { label: string; ink: Ink; pts: Point[] }[];
  timeline: boolean;
}

export interface Check {
  law: string;
  lean: string | null;
  residual: number;
  tolerance: number;
}

export interface Opened {
  scene: number;
  spec: Spec;
  charts: Chart[];
  checks: Check[];
}

export type Params = Record<string, number>;
export type Source = { id: string } | { file: string };

/** A thing near another one on the map, with a place of its own. */
export interface Spot {
  thing: number;
  x: number;
  y: number;
  r: number;
}

/** One step on the way between two things, and which end of the link it starts from. */
export interface Step {
  to: number;
  forward: boolean;
  relation: number;
  line: number;
}

interface Abi {
  memory: WebAssembly.Memory;
  gp_alloc(len: number): number;
  gp_call(ptr: number, len: number): number;
  gp_free_result(ptr: number): void;
  gp_map(ptr: number, len: number): number;
}

export class Core {
  private constructor(private readonly abi: Abi) {}

  static async load(url = "./gp.wasm"): Promise<Core> {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`The physics core is missing (${response.status}). Run "npm run core".`);
    const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
    return new Core(instance.exports as unknown as Abi);
  }

  private call<T>(request: object): T {
    const bytes = new TextEncoder().encode(JSON.stringify(request));
    const ptr = this.abi.gp_alloc(bytes.length);
    new Uint8Array(this.abi.memory.buffer, ptr, bytes.length).set(bytes);
    const out = this.abi.gp_call(ptr, bytes.length);
    // The call may have grown the memory, so the buffer is read afresh.
    const size = new DataView(this.abi.memory.buffer).getUint32(out, true);
    const text = new TextDecoder().decode(new Uint8Array(this.abi.memory.buffer, out + 4, size));
    this.abi.gp_free_result(out);
    const reply = JSON.parse(text) as { ok: T } | { error: string };
    if ("error" in reply) throw new Error(reply.error);
    return reply.ok;
  }

  /** Hands the bytes of `map.bin` to the core. */
  map(bytes: ArrayBuffer): boolean {
    const ptr = this.abi.gp_alloc(bytes.byteLength);
    new Uint8Array(this.abi.memory.buffer, ptr, bytes.byteLength).set(new Uint8Array(bytes));
    return this.abi.gp_map(ptr, bytes.byteLength) === 1;
  }

  around = (thing: number, most: number) => this.call<Spot[]>({ op: "around", thing, most });
  way = (from: number, to: number) => this.call<Step[] | null>({ op: "way", from, to });
  catalog = () => this.call<Spec[]>({ op: "catalog" });
  open = (source: Source, params: Params) => this.call<Opened>({ op: "open", ...source, params });
  frame = (scene: number, t: number) => this.call<Frame>({ op: "frame", scene, t });
  sample = (source: Source, params: Params, t: number) =>
    this.call<{ readouts: Readout[]; worst_law: number }>({ op: "sample", ...source, params, t });
  judge = (source: Source) => this.call<Verdict>({ op: "judge", ...source });
  close = (scene: number) => this.call<null>({ op: "close", scene });
}
