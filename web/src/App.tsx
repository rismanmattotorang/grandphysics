import katex from "katex";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { Suspense, lazy, useEffect, useMemo, useRef, useState } from "react";
import type { Check, Core, LeanRef, Opened, Param, Params, Source } from "./core";
import { number } from "./format";
import logoDark from "./logo-dark.svg";
import logoLight from "./logo-light.svg";
import { Plot } from "./Plot";
import { Stage } from "./Stage";
import { useTheme } from "./theme";

const Cloud = lazy(() => import("./Cloud"));
const LIVE = "live";

const DOMAINS: Record<string, string> = {
  mechanics: "Mechanics",
  waves: "Waves",
  quantum: "Quantum",
  thermal: "Thermal",
  relativity: "Relativity",
  condensed_matter: "Condensed matter",
};

export interface Binding {
  kind: string;
  signature: string;
  doc?: string;
  source: string | null;
  path: string;
  line: number;
}

export interface Bindings {
  libraries: { repo: string; commit: string; stats: { declarations: number; propositions: number } }[];
  decls: Record<string, Binding>;
}

function useHash(): string {
  const [hash, set] = useState(() => location.hash.slice(1));
  useEffect(() => {
    const changed = () => set(location.hash.slice(1));
    addEventListener("hashchange", changed);
    return () => removeEventListener("hashchange", changed);
  }, []);
  return hash;
}

/** The scene file that `gp serve` watches, re-read as it changes on disk. */
function useLiveFile(on: boolean): string | null {
  const [text, set] = useState<string | null>(null);
  useEffect(() => {
    if (!on) return;
    let stopped = false;
    const poll = async () => {
      const r = await fetch("./live.gpscene.json").catch(() => null);
      if (r?.ok && !stopped) set(await r.text());
    };
    void poll();
    const timer = setInterval(poll, 700);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [on]);
  return text;
}

/** Opens a scene in the core and closes the one it replaces. */
function useScene(core: Core, source: Source | null, params: Params) {
  const [state, set] = useState<{ opened: Opened | null; error: string | null }>({ opened: null, error: null });
  const slot = useRef<number | null>(null);
  useEffect(() => {
    if (!source) return;
    try {
      const opened = core.open(source, params);
      if (slot.current !== null) core.close(slot.current);
      slot.current = opened.scene;
      set({ opened, error: null });
    } catch (e) {
      // The last good scene stays on screen while a file is mid-edit.
      set((s) => ({ ...s, error: e instanceof Error ? e.message : String(e) }));
    }
  }, [core, source, params]);
  return state;
}

function useClock(duration: number, playing: boolean) {
  const [t, setT] = useState(0);
  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let id = requestAnimationFrame(function tick(now) {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      setT((t) => (t + dt) % duration);
      id = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(id);
  }, [duration, playing]);
  return [t, setT] as const;
}

function Slider({ p, value, change }: { p: Param; value: number; change: (v: number) => void }) {
  if (p.options?.length) {
    return (
      <fieldset className="options">
        <legend>{p.label}</legend>
        {p.options.map((name, i) => (
          <label key={name}>
            <input type="radio" name={p.id} checked={Math.round(value) === i} onChange={() => change(i)} />
            <span>{name}</span>
          </label>
        ))}
      </fieldset>
    );
  }
  return (
    <label className="slider">
      <span>
        {p.label} <em>{p.symbol}</em>
      </span>
      <output>
        {number(value)} {p.unit}
      </output>
      <input type="range" min={p.min} max={p.max} step={p.step} value={value} onChange={(e) => change(e.target.valueAsNumber)} />
    </label>
  );
}

function Law({ check }: { check: Check }) {
  const holds = check.residual <= check.tolerance;
  return (
    <li className={holds ? "law" : "law broken"}>
      <span aria-hidden="true">{holds ? "✓" : "!"}</span>
      <div>
        {check.law}
        <small>
          {holds ? "Holds" : "Fails"}: error {number(check.residual)}, tolerance {number(check.tolerance)}.{" "}
          {check.lean ? "Proved in Lean." : "Standard physics, not yet stated in the library."}
        </small>
      </div>
    </li>
  );
}

function Lean({ lean, binding }: { lean: LeanRef; binding?: Binding }) {
  const short = lean.name.split(".").at(-1);
  return (
    <details className="lean">
      <summary>
        <code>{short}</code> <small>{lean.role === "defines" ? "definition" : "theorem"}</small>
        <p>{lean.note}</p>
      </summary>
      <pre>
        {binding ? `${binding.kind} ${lean.name} ${binding.signature}` : lean.name}
      </pre>
      {binding?.doc && <p>{binding.doc}</p>}
      {binding?.source && (
        <a href={binding.source} target="_blank" rel="noreferrer">
          Open the source, line {binding.line}
        </a>
      )}
    </details>
  );
}

export function App({ core, bindings }: { core: Core; bindings: Bindings }) {
  const theme = useTheme();
  const calm = useReducedMotion();
  const catalog = useMemo(() => core.catalog(), [core]);
  const hash = useHash();
  const live = hash === LIVE;
  const file = useLiveFile(live);
  const id = catalog.find((s) => s.id === hash)?.id ?? catalog[0]?.id ?? "";
  const source = useMemo<Source | null>(() => (live ? (file === null ? null : { file }) : { id }), [live, file, id]);

  const [edits, setEdits] = useState<{ key: string; params: Params }>({ key: "", params: {} });
  const key = live ? LIVE : id;
  const params = useMemo(() => (edits.key === key ? edits.params : {}), [edits, key]);
  const { opened, error } = useScene(core, source, params);

  const [playing, setPlaying] = useState(!calm);
  const [t, setT] = useClock(opened?.spec.duration ?? 1, playing && opened !== null);
  useEffect(() => setT(0), [key, setT]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && /^(INPUT|BUTTON|SUMMARY|A)$/.test(e.target.tagName);
      if (e.key === " " && !typing) {
        e.preventDefault();
        setPlaying((p) => !p);
      }
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, []);

  const frame = useMemo(() => (opened ? core.frame(opened.scene, t) : null), [core, opened, t]);
  const equation = useMemo(
    () => (opened?.spec.equation ? katex.renderToString(opened.spec.equation, { displayMode: true, throwOnError: false }) : ""),
    [opened?.spec.equation],
  );
  const library = bindings.libraries[0];

  return (
    <div className="app">
      <nav aria-label="Scenes">
        <img src={theme.dark ? logoDark : logoLight} alt="GrandPhysics" className="logo" />
        {live && (
          <a href={`#${LIVE}`} aria-current="page">
            Live file
          </a>
        )}
        {catalog.map((s, i) => (
          <div key={s.id}>
            {s.domain !== catalog[i - 1]?.domain && <h2>{DOMAINS[s.domain] ?? s.domain}</h2>}
            <a href={`#${s.id}`} aria-current={!live && s.id === id ? "page" : undefined}>
              {s.title}
            </a>
          </div>
        ))}
      </nav>

      <main>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {!opened || !frame ? (
          <p className="muted">{live ? "Waiting for the scene file." : "Opening the scene."}</p>
        ) : (
          <>
            <AnimatePresence mode="wait">
              <motion.header key={opened.spec.id} initial={{ opacity: 0, y: calm ? 0 : 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.16 }}>
                <h1>{opened.spec.title}</h1>
                <p>{opened.spec.idea}</p>
              </motion.header>
            </AnimatePresence>
            <div className="stages">
              {frame.panels.map((panel, i) => (
                <Stage key={i} panel={panel} theme={theme} label={panel.title || opened.spec.title} />
              ))}
              {frame.cloud?.length ? (
                <Suspense fallback={<div className="stage" />}>
                  <Cloud points={frame.cloud} theme={theme} turning={playing && !calm} />
                </Suspense>
              ) : null}
            </div>
            <div className="transport">
              <button type="button" onClick={() => setPlaying(!playing)}>
                {playing ? "Pause" : "Play"}
              </button>
              <input
                type="range"
                aria-label="Time"
                min={0}
                max={opened.spec.duration}
                step={opened.spec.duration / 1000}
                value={t}
                onChange={(e) => {
                  setPlaying(false);
                  setT(Math.min(e.target.valueAsNumber, opened.spec.duration * (1 - 1e-9)));
                }}
              />
              <output>
                {t.toFixed(1)} / {number(opened.spec.duration)} s
              </output>
            </div>
            <div className="plots">
              {opened.charts.map((c) => (
                <Plot key={c.title} chart={c} cursor={t} theme={theme} />
              ))}
            </div>
          </>
        )}
      </main>

      {opened && frame && (
        <aside>
          <section>
            {opened.spec.params.map((p) => (
              <Slider key={p.id} p={p} value={params[p.id] ?? p.default} change={(v) => setEdits({ key, params: { ...params, [p.id]: v } })} />
            ))}
            {Object.keys(params).length > 0 && (
              <button type="button" className="quiet" onClick={() => setEdits({ key, params: {} })}>
                Reset the sliders
              </button>
            )}
          </section>
          {equation && <div className="equation" dangerouslySetInnerHTML={{ __html: equation }} />}
          <section>
            <h2>Now</h2>
            <dl>
              {frame.readouts.map((r) => (
                <div key={r.label}>
                  <dt>{r.label}</dt>
                  <dd>
                    {number(r.value)} {r.unit}
                  </dd>
                </div>
              ))}
            </dl>
          </section>
          <section>
            <h2>Try this</h2>
            <ul className="explore">
              {opened.spec.explore.map((e) => (
                <li key={e}>{e}</li>
              ))}
            </ul>
          </section>
          <section>
            <h2>Laws checked on this run</h2>
            <ul className="laws">
              {opened.checks.map((c) => (
                <Law key={c.law} check={c} />
              ))}
            </ul>
          </section>
          <section>
            <h2>Lean source</h2>
            {opened.spec.lean.map((l) => (
              <Lean key={l.name} lean={l} binding={bindings.decls[l.name]} />
            ))}
            {library && (
              <p className="muted small">
                From {library.repo} at {library.commit.slice(0, 10)}: {library.stats.declarations.toLocaleString("en")} declarations.
              </p>
            )}
          </section>
        </aside>
      )}
    </div>
  );
}
