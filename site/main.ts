import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "./style.css";
import { Core, type Opened, type Panel, type Params } from "../web/src/core";
import { number } from "../web/src/format";
import { paint } from "../web/src/paint";
import { picture } from "../web/src/picture";
import { DARK, LIGHT, type Theme } from "../web/src/theme";

/** The scenes on the bench, each with the sliders that change its law or its look the most. */
const BENCH: [id: string, sliders: string[], start: Params][] = [
  ["orbit", ["e", "a"], { e: 0.6 }],
  ["double-pendulum", ["a1", "offset"], {}],
  ["light-wave", ["ey", "phase"], { ey: 1, phase: 90 }],
  ["tennis-racket", ["spin", "nudge"], {}],
  ["harmonic-oscillator", ["m", "method"], {}],
  ["charges", ["q1", "q2", "radius"], {}],
];

const $ = <T extends HTMLElement>(selector: string): T => {
  const found = document.querySelector<T>(selector);
  if (!found) throw new Error(`The page has no ${selector}`);
  return found;
};
const make = (tag: string, text = "", className = "") => Object.assign(document.createElement(tag), { textContent: text, className });

function fit(canvas: HTMLCanvasElement, panel: Panel, theme: Theme) {
  const g = canvas.getContext("2d");
  const [w, h, scale] = [canvas.clientWidth, canvas.clientHeight, Math.min(2, devicePixelRatio)];
  if (!g || !w) return;
  const [pw, ph] = [Math.round(w * scale), Math.round(h * scale)];
  if (canvas.width !== pw || canvas.height !== ph) Object.assign(canvas, { width: pw, height: ph });
  g.setTransform(scale, 0, 0, scale, 0, 0);
  g.clearRect(0, 0, w, h);
  paint(g, panel, w, h, theme);
}

/** Calls `step` with the seconds since the last call while `element` is on screen. */
function whileVisible(element: Element, step: (dt: number) => void) {
  let id = 0;
  let last = 0;
  const tick = (now: number) => {
    step(Math.min(0.1, (now - last) / 1000));
    last = now;
    id = requestAnimationFrame(tick);
  };
  new IntersectionObserver(([entry]) => {
    cancelAnimationFrame(id);
    if (!entry?.isIntersecting) return;
    last = performance.now();
    id = requestAnimationFrame(tick);
  }).observe(element);
}

function bench(core: Core) {
  const panels = $(".panels");
  const pause = $<HTMLButtonElement>(".pause");
  let open: Opened | null = null;
  let params: Params = {};
  let t = 0;
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let dirty = true;

  const laws = () => {
    if (!open) return;
    $(".laws").replaceChildren(
      ...open.checks.map((c) => {
        const ok = c.residual <= c.tolerance;
        const row = make("div");
        const dt = make("dt");
        dt.append(make("span", ok ? "✓" : "✗", ok ? "ok" : "bad"), make("span", c.law));
        row.append(dt, make("dd", `error ${number(c.residual)}, allowed ${number(c.tolerance)}`));
        return row;
      }),
    );
  };
  const run = (id: string) => {
    if (open) core.close(open.scene);
    open = core.open({ id }, params);
    dirty = true;
    laws();
  };
  const choose = (index: number) => {
    const entry = BENCH[index];
    if (!entry) return;
    const [id, sliders, start] = entry;
    params = { ...start };
    t = 0;
    run(id);
    if (!open) return;
    const { spec } = open;
    tabs.forEach((tab, i) => {
      tab.setAttribute("aria-selected", String(i === index));
      tab.tabIndex = i === index ? 0 : -1;
    });
    $(".name").textContent = spec.title;
    $(".idea").textContent = spec.idea;
    const cited = spec.lean.find((l) => l.role === "checks") ?? spec.lean[0];
    $(".lean").replaceChildren("Lean source: ", make("code", cited?.name ?? ""));
    $(".controls").replaceChildren(
      ...spec.params.filter((p) => sliders.includes(p.id)).map((p) => {
        const label = make("label");
        const output = make("output");
        const input = Object.assign(document.createElement("input"), { type: "range", min: `${p.min}`, max: `${p.max}`, step: `${p.step}` });
        input.value = `${params[p.id] ?? p.default}`;
        const show = () => (output.textContent = p.options ? (p.options[Number(input.value)] ?? "") : `${number(Number(input.value))} ${p.unit}`);
        input.addEventListener("input", () => {
          params[p.id] = Number(input.value);
          show();
          run(id);
        });
        show();
        label.append(make("span", p.label), output, input);
        return label;
      }),
    );
    panels.replaceChildren();
  };
  const tabs = BENCH.map(([id], i) => {
    const tab = make("button", core.catalog().find((s) => s.id === id)?.title ?? id) as HTMLButtonElement;
    tab.type = "button";
    tab.setAttribute("role", "tab");
    tab.addEventListener("click", () => choose(i));
    tab.addEventListener("keydown", (e) => {
      const to = e.key === "ArrowRight" ? i + 1 : e.key === "ArrowLeft" ? i - 1 : null;
      if (to === null) return;
      const next = (to + BENCH.length) % BENCH.length;
      choose(next);
      tabs[next]?.focus();
    });
    return tab;
  });
  $(".tabs").append(...tabs);
  const label = () => (pause.textContent = playing ? "Pause" : "Play");
  pause.addEventListener("click", () => {
    playing = !playing;
    label();
  });
  label();
  new ResizeObserver(() => (dirty = true)).observe(panels);
  choose(0);
  whileVisible(panels, (dt) => {
    if (!open || (!playing && !dirty)) return;
    if (playing) t = (t + dt) % open.spec.duration;
    dirty = false;
    const frame = core.frame(open.scene, t);
    const shown = frame.cloud?.length ? [picture(frame)] : frame.panels.slice(0, 2);
    while (panels.childElementCount < shown.length) {
      const canvas = make("canvas") as HTMLCanvasElement;
      canvas.setAttribute("role", "img");
      canvas.setAttribute("aria-label", shown[panels.childElementCount]?.title || open.spec.title);
      panels.append(canvas);
    }
    shown.forEach((panel, i) => fit(panels.children[i] as HTMLCanvasElement, panel, DARK));
  });
}

function grid(core: Core) {
  const seen = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        seen.unobserve(e.target);
        start(e.target as HTMLAnchorElement);
      }
    },
    { rootMargin: "300px" },
  );
  const start = (card: HTMLAnchorElement) => {
    const canvas = card.querySelector("canvas");
    if (!canvas) return;
    const { scene, spec } = core.open({ id: card.dataset.id ?? "" }, {});
    let t = 0.3 * spec.duration;
    const draw = () => fit(canvas, picture(core.frame(scene, t)), LIGHT);
    draw();
    let id = 0;
    let last = 0;
    const tick = (now: number) => {
      t = (t + Math.min(0.1, (now - last) / 1000)) % spec.duration;
      last = now;
      draw();
      id = requestAnimationFrame(tick);
    };
    const play = () => {
      cancelAnimationFrame(id);
      last = performance.now();
      id = requestAnimationFrame(tick);
    };
    const stop = () => cancelAnimationFrame(id);
    card.addEventListener("pointerenter", play);
    card.addEventListener("focus", play);
    card.addEventListener("pointerleave", stop);
    card.addEventListener("blur", stop);
  };
  for (const spec of core.catalog()) {
    const card = Object.assign(make("a") as HTMLAnchorElement, { href: `./play/#${spec.id}` });
    card.dataset.id = spec.id;
    const canvas = make("canvas");
    canvas.setAttribute("aria-hidden", "true");
    card.append(canvas, make("h3", spec.title), make("p", spec.idea));
    $(".grid").append(card);
    seen.observe(card);
  }
}

if (document.querySelector(".live")) {
  Core.load("./play/gp.wasm").then(
    (core) => {
      bench(core);
      grid(core);
    },
    () => {
      $(".name").textContent = "The simulator did not load";
      $(".idea").textContent = "Your browser may block WebAssembly. The film below shows what it does.";
    },
  );
}
