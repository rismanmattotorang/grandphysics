import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import { Core, type Params } from "../../web/src/core";
import { paint } from "../../web/src/paint";
import { picture } from "../../web/src/picture";
import { DARK } from "../../web/src/theme";

// The film is a function of time, like a scene. `render.mjs` asks for one frame after another.

type Play = { id: string; params?: Params; from?: number; speed?: number; shift?: number };
type Line = [at: number, role: string, asks: string, answer: string, ok: boolean];
type Shot = { length: number; words: [from: number, to: number, text: string, place: "" | "big" | "top", sub?: string][]; play?: Play; startAt?: number; grid?: boolean; log?: Line[]; end?: number; dim?: number };

// The answers in the log are what the tools returned for these requests.
export const SHOTS: Record<string, Shot> = {
  open: {
    length: 10,
    startAt: 3.2,
    play: { id: "double-pendulum", shift: 440 },
    words: [[0.3, 3.1, "You learned physics\nas symbols.", "big"], [3.8, 9.7, "It was always\nmotion.", "big"]],
  },
  title: {
    length: 7,
    play: { id: "galaxy", from: 2, speed: 2.2 },
    words: [[0.3, 6.7, "GrandPhysics", "big"], [0.9, 6.7, "", "", "One place to learn physics, to teach it and to work out what comes next."]],
  },
  predict: {
    length: 14,
    words: [[0.2, 5.6, "Guess first.", "", "For a class: every scene asks a question before it answers one."], [5.8, 13.8, "Then watch what happens.", "", "Nobody marked the right option. The simulator ran both orbits and measured it."]],
  },
  sweep: {
    length: 11,
    words: [[0.2, 10.8, "Find the pattern.", "", "Thirty-one experiments with one slider. The curve is Kepler's third law."]],
  },
  ide: {
    length: 13.5,
    words: [[0.2, 6.6, "Read why it holds.", "", "The Lean proof and its open goal sit beside the motion."], [6.8, 13.3, "Break it, and learn more.", "", "A careless integrator gains energy. The theorem on the left says exactly how fast."]],
  },
  ask: {
    length: 15,
    words: [[0.2, 7, "Ask it.", "", "The model runs on your own computer, without network and without an account."], [7.2, 14.8, "See what the answer rests on.", "", "Runs, calculations and theorems, or “not checked”. We shortened the wait of 15 seconds."]],
  },
  map: {
    length: 15,
    words: [[0.2, 6.2, "See how it hangs together.", "", "36,479 theorems, concepts and simulations, by what they use."], [6.4, 14.8, "Find the way between two ideas.", "", "From a pendulum to the hydrogen atom, with the reason for each step."]],
  },
  agents: {
    length: 15,
    words: [[0.2, 14.8, "For research, agents propose.\nThe simulator and the kernel decide.", "top"]],
    log: [
      [1.4, "Scene author", "A spring pendulum, with a drag term that it forgot to mention", "Refused. Energy drifts by 1.07e-2, and 1e-6 is allowed", false],
      [4.2, "Prover", "theorem kepler (h : T ^ 2 = a ^ 3) : T = a := by sorry", "Refused. “sorry” is not a proof", false],
      [7.0, "Experimenter", "Period for orbits of 0.5, 1, 1.5 and 2 AU", "0.353, 1.000, 1.837 and 2.828 years", true],
      [9.8, "Prover", "theorem shadow: symplectic Euler keeps q² + p² − h·q·p", "Accepted by the Lean kernel", true],
    ],
  },
  scenes: { length: 8.5, grid: true, words: [[0.2, 8.3, "Forty-six scenes.\nA pendulum to string theory.", "top"]] },
  end: {
    length: 8,
    end: 2,
    play: { id: "orbit", params: { e: 0.6 }, speed: 0.35, shift: 430 },
    words: [[0.3, 7.6, "See the law move.\nRead why it holds.", "top"]],
  },
};

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const clamp = (x: number) => Math.min(1, Math.max(0, x));
const ease = (x: number) => 1 - (1 - clamp(x)) ** 3;
const core = await Core.load("/web/public/gp.wasm");
const open = new Map<string, { scene: number; duration: number }>();
const scene = ({ id, params = {} }: Play) => {
  let slot = open.get(id);
  if (!slot) {
    const { scene, spec } = core.open({ id }, params);
    open.set(id, (slot = { scene, duration: spec.duration }));
  }
  return slot;
};

function draw(canvas: HTMLCanvasElement, play: Play, t: number, w: number, h: number) {
  const s = scene(play);
  const frame = core.frame(s.scene, ((play.from ?? 0) + t * (play.speed ?? 1)) % s.duration);
  canvas.width = w;
  canvas.height = h;
  const g = canvas.getContext("2d");
  if (!g) return;
  // Marks are made for a panel of a few hundred pixels, so a large picture is drawn small and scaled.
  const scale = h / (h > 500 ? 420 : 200);
  g.scale(scale, scale);
  paint(g, picture(frame), w / scale, h / scale, DARK);
}

const catalog = core.catalog();
for (const s of catalog) {
  const card = document.createElement("div");
  card.append(document.createElement("canvas"), s.title);
  $("grid").append(card);
}

/** Draws the film at `t` seconds into a shot. */
export function seek(name: string, t: number) {
  const shot = SHOTS[name];
  if (!shot) throw new Error(name);
  const caption = $("caption");
  const sub = $("sub");
  caption.textContent = sub.textContent = "";
  for (const [from, to, text, place, more] of shot.words) {
    if (t < from || t > to) continue;
    const seen = Math.min(ease((t - from) / 0.5), clamp((to - t) / 0.3));
    if (text) {
      caption.textContent = text;
      caption.className = place;
      caption.style.opacity = `${seen}`;
      caption.style.transform = `translateY(${(1 - ease((t - from) / 0.7)) * 24}px)`;
    }
    if (more) {
      sub.textContent = more;
      sub.style.opacity = `${Math.min(clamp((t - from - 0.35) / 0.5), clamp((to - t) / 0.3))}`;
    }
  }
  $("grid").hidden = !shot.grid;
  $("log").hidden = !shot.log;
  $("end").hidden = !shot.end;
  $("scene").hidden = !shot.play;
  if (shot.end) $("end").style.opacity = `${ease((t - shot.end) / 0.6)}`;
  if (shot.play) {
    const at = Math.max(0, t - (shot.startAt ?? 0));
    draw($("scene"), shot.play, at, 1920, 1080);
    $("scene").style.transform = `translate(${shot.play.shift ?? 0}px, ${shot.end ? 90 : 0}px)`;
    $("scene").style.opacity = `${clamp((t - (shot.startAt ?? 0)) / 0.8) * clamp((shot.length - t) / 0.4)}`;
  }
  if (shot.grid)
    catalog.forEach((s, i) => {
      const card = $("grid").children[i] as HTMLElement;
      card.style.opacity = `${ease((t - 0.3 - i * 0.04) / 0.5)}`;
      draw(card.querySelector("canvas") as HTMLCanvasElement, { id: s.id, from: 0.3 * s.duration, speed: s.duration > 30 ? 2 : 1 }, t, 198, 82);
    });
  if (shot.log) {
    $("log").replaceChildren(
      ...shot.log.map(([at, role, asks, answer, ok]) => {
        const row = document.createElement("div");
        const part = (tag: string, text: string, from: number, className = "") => {
          const el = Object.assign(document.createElement(tag), { textContent: text, className });
          el.style.opacity = `${ease((t - from) / 0.4)}`;
          return el;
        };
        row.style.opacity = `${ease((t - at) / 0.3)}`;
        row.append(part("b", role, at), part("code", asks.slice(0, Math.ceil(clamp((t - at - 0.2) / 1) * asks.length)), at), part("span", answer, at + 1.5, ok ? "yes" : "no"));
        return row;
      }),
    );
  }
}
Object.assign(window, { film: { SHOTS, seek } });
