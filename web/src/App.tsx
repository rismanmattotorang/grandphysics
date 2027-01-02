import katex from "katex";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Check, Core, LeanRef, Opened, Param, Params, Source, Spec } from "./core";
import { DOMAINS } from "./domains";
import { save, savePicture, table } from "./export";
import { number } from "./format";
import { Gallery, matches } from "./Gallery";
import logoDark from "./logo-dark.svg";
import logoLight from "./logo-light.svg";
import { Plot } from "./Plot";
import { remember } from "./progress";
import { Question } from "./Question";
import { Stage } from "./Stage";
import { Sweep } from "./Sweep";
import { type Theme, useTheme } from "./theme";

// Three.js is large, and only the scenes with a cloud need it.
const Cloud = lazy(() => import("./Cloud"));

const Library = lazy(() => import("./Library"));
const MapPage = lazy(() => import("./MapPage"));

const LIVE = "live";
const LIBRARY = /^library(?:\/(.*))?$/;
/** `#map/<id>` chooses a thing, and `#map/<id>|<id>` asks how two are connected. No id has a bar in it. */
const MAP = /^map(?:\/(.*))?$/;
const SPEEDS = [0.25, 0.5, 1, 2];

export interface Binding {
  kind: string;
  signature: string;
  doc?: string;
  source: string | null;
  path: string;
  line: number;
}

export interface Bindings {
  libraries: { repo: string; url: string; commit: string; stats: { declarations: number; propositions: number } }[];
  decls: Record<string, Binding>;
}

/** `#orbit?a=2&e=0.3` names a scene and the sliders that differ from their defaults. Lean names may hold any letter. */
function parse(hash: string): { id: string; params: Params } {
  const [id = "", query = ""] = hash.replace(/^#/, "").split("?");
  const params: Params = {};
  for (const [k, v] of new URLSearchParams(query)) if (v !== "" && Number.isFinite(Number(v))) params[k] = Number(v);
  try {
    return { id: decodeURIComponent(id), params };
  } catch {
    return { id, params };
  }
}

function useRoute() {
  const [route, set] = useState(() => parse(location.hash));
  useEffect(() => {
    const changed = () => set(parse(location.hash));
    addEventListener("hashchange", changed);
    return () => removeEventListener("hashchange", changed);
  }, []);
  return route;
}

const link = (id: string, params: Params) => {
  const query = new URLSearchParams(Object.entries(params).map(([k, v]) => [k, String(v)])).toString();
  return `#${id}${query && `?${query}`}`;
};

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
function useScene(core: Core, source: Source | null, params: Params | null) {
  const [state, set] = useState<{ opened: Opened | null; error: string | null }>({ opened: null, error: null });
  const slot = useRef<number | null>(null);
  useEffect(
    () => () => {
      if (slot.current !== null) core.close(slot.current);
      slot.current = null;
    },
    [core],
  );
  useEffect(() => {
    if (!source) return;
    if (!params) {
      if (slot.current !== null) core.close(slot.current);
      slot.current = null;
      set({ opened: null, error: null });
      return;
    }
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

function useClock(duration: number, playing: boolean, speed: number) {
  const [t, setT] = useState(0);
  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let id = requestAnimationFrame(function tick(now) {
      // The time of a frame can lie before the time at which it was requested.
      const dt = speed * Math.min(0.1, Math.max(0, now - last) / 1000);
      last = now;
      setT((t) => (t + dt) % duration);
      id = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(id);
  }, [duration, playing, speed]);
  return [t, setT] as const;
}

function Slider({ p, value, kept, change }: { p: Param; value: number; kept?: number; change: (v: number) => void }) {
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
        {kept !== undefined && kept !== value && <small> was {number(kept)}</small>}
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
      <p className="links">
        {binding?.source && (
          <a href={binding.source} target="_blank" rel="noreferrer">
            Open the source, line {binding.line}
          </a>
        )}
      </p>
    </details>
  );
}

/** The list of scenes beside a scene. */
function Scenes({ catalog, current, live, logo }: { catalog: Spec[]; current: string; live: boolean; logo: string }) {
  const [query, setQuery] = useState("");
  const shown = catalog.filter((s) => matches(s, query));
  const ref = useRef<HTMLElement>(null);
  // Bring the open scene into view when arriving by link or keyboard.
  useEffect(() => {
    void ref.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest", inline: "center" });
  }, [current]);
  return (
    <nav aria-label="Scenes" ref={ref}>
      <a href="#" className="home" aria-label="GrandPhysics, all scenes">
        <img src={logo} alt="" className="logo" width="152" height="28" />
      </a>
      <input type="search" id="search" placeholder="Search" aria-label="Search scenes" value={query} onChange={(e) => setQuery(e.target.value)} />
      {live && (
        <a href={`#${LIVE}`} aria-current="page">
          Live file
        </a>
      )}
      {shown.map((s, i) => (
        <div key={s.id}>
          {s.domain !== shown[i - 1]?.domain && <h2>{DOMAINS[s.domain] ?? s.domain}</h2>}
          <a href={`#${s.id}`} aria-current={!live && s.id === current ? "page" : undefined}>
            {s.title}
          </a>
        </div>
      ))}
    </nav>
  );
}

const KEYS = [
  ["Space", "Play or pause"],
  ["← →", "Step through time"],
  ["R", "Start again"],
  ["K", "Keep this run to compare, or let it go"],
  ["[ ]", "Previous or next scene"],
  ["G", "All scenes"],
  ["L", "The whole library"],
  ["M", "The map of the library"],
  ["/", "Search"],
  ["?", "This list"],
];

const TABS = ["Explore", "Laws", "Lean"] as const;

function Player({ core, bindings, catalog, theme, id, initial, live }: { core: Core; bindings: Bindings; catalog: Spec[]; theme: Theme; id: string; initial: Params; live: boolean }) {
  const calm = useReducedMotion();
  const file = useLiveFile(live);
  const source = useMemo<Source | null>(() => (live ? (file === null ? null : { file }) : { id }), [live, file, id]);
  const [params, setParams] = useState(initial);
  const { opened, error } = useScene(core, source, params);

  // The run that stays on screen while the sliders move.
  const [keptParams, keep] = useState<Params | null>(null);
  const { opened: kept } = useScene(core, source, keptParams);

  const [playing, setPlaying] = useState(!calm);
  const [speed, setSpeed] = useState(1);
  const duration = opened?.spec.duration ?? 1;
  const [t, setT] = useClock(duration, playing && opened !== null, speed);
  const [tab, setTab] = useState<(typeof TABS)[number]>("Explore");
  const [view, setView] = useState<"time" | "sweep">("time");
  const [note, setNote] = useState("");
  const help = useRef<HTMLDialogElement>(null);
  const stages = useRef<HTMLDivElement>(null);

  // The address always describes what is on screen. Browsers limit how often it may change.
  useEffect(() => {
    if (live) return;
    // A link that was followed in the meantime wins.
    const from = location.hash;
    const timer = setTimeout(() => location.hash === from && history.replaceState(null, "", link(id, params)), 300);
    return () => clearTimeout(timer);
  }, [id, live, params]);
  useEffect(() => {
    if (!note) return;
    const timer = setTimeout(() => setNote(""), 2500);
    return () => clearTimeout(timer);
  }, [note]);

  const index = catalog.findIndex((s) => s.id === id);
  const toggleKept = useCallback(() => keep((k) => (k ? null : params)), [params]);
  const scrub = useCallback(
    (to: number) => {
      setPlaying(false);
      setT(Math.min(Math.max(0, to), duration * (1 - 1e-9)));
    },
    [duration, setT],
  );
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey || help.current?.open) return;
      const on = e.target instanceof HTMLElement ? e.target.tagName : "";
      const element = /^(INPUT|SELECT|TEXTAREA)$/.test(on);
      // Space and the arrows belong to the focused control.
      if (element || (e.key === " " && /^(BUTTON|SUMMARY|A)$/.test(on))) return;
      const go = (d: number) => {
        const next = catalog[(index + d + catalog.length) % catalog.length];
        if (next) location.hash = next.id;
      };
      const act: Record<string, () => void> = {
        " ": () => setPlaying((p) => !p),
        ArrowRight: () => scrub(t + duration / 100),
        ArrowLeft: () => scrub(t - duration / 100),
        r: () => setT(0),
        k: toggleKept,
        "[": () => go(-1),
        "]": () => go(1),
        "?": () => help.current?.showModal(),
      };
      const run = act[e.key];
      if (!run) return;
      e.preventDefault();
      run();
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, [catalog, duration, index, scrub, setT, t, toggleKept]);

  const frame = useMemo(() => (opened ? core.frame(opened.scene, t) : null), [core, opened, t]);
  const ghost = useMemo(() => (kept ? core.frame(kept.scene, t) : null), [core, kept, t]);
  const equation = useMemo(
    () => (opened?.spec.equation ? katex.renderToString(opened.spec.equation, { displayMode: true, throwOnError: false }) : ""),
    [opened?.spec.equation],
  );
  const library = bindings.libraries[0];
  const broken = opened?.checks.filter((c) => c.residual > c.tolerance).length ?? 0;
  const value = (p: Param) => params[p.id] ?? p.default;

  return (
    <div className="app">
      <Scenes catalog={catalog} current={id} live={live} logo={theme.dark ? logoDark : logoLight} />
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
            <div className="title">
              <AnimatePresence mode="wait">
                <motion.header key={opened.spec.id} initial={{ opacity: 0, y: calm ? 0 : 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.16 }}>
                  <h1>{opened.spec.title}</h1>
                  <p>{opened.spec.idea}</p>
                </motion.header>
              </AnimatePresence>
              <div className="actions">
                {!live && (
                  <button
                    type="button"
                    className="plain"
                    onClick={() => {
                      const url = location.href.split("#")[0] + link(id, params);
                      navigator.clipboard.writeText(url).then(
                        () => setNote("Link copied, with your slider settings"),
                        () => setNote("The browser refused. Copy the address bar instead."),
                      );
                    }}
                  >
                    Copy link
                  </button>
                )}
                <details className="menu">
                  <summary>Export</summary>
                  <div>
                    <button type="button" className="plain" onClick={() => stages.current && savePicture(stages.current, `${opened.spec.id}.png`, theme)}>
                      Picture (PNG)
                    </button>
                    {opened.charts.map((c) => (
                      <button key={c.title} type="button" className="plain" onClick={() => save(table(c), `${opened.spec.id}-${c.title.toLowerCase().replace(/\W+/g, "-")}.csv`)}>
                        {c.title} (CSV)
                      </button>
                    ))}
                  </div>
                </details>
                <button type="button" className="plain" aria-label="Keyboard shortcuts" onClick={() => help.current?.showModal()}>
                  ?
                </button>
              </div>
            </div>
            <div className="stages" ref={stages}>
              {frame.panels.map((panel, i) => (
                <Stage key={i} panel={panel} ghost={ghost?.panels[i]} theme={theme} label={panel.title || opened.spec.title} />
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
              <input type="range" aria-label="Time" min={0} max={duration} step={duration / 1000} value={t} onChange={(e) => scrub(e.target.valueAsNumber)} />
              <output>
                {t.toFixed(1)} / {number(duration)} s
              </output>
              <select aria-label="Speed" value={speed} onChange={(e) => setSpeed(Number(e.target.value))}>
                {SPEEDS.map((s) => (
                  <option key={s} value={s}>
                    {s}×
                  </option>
                ))}
              </select>
              <button type="button" className={kept ? "plain on" : "plain"} aria-pressed={kept !== null} onClick={toggleKept}>
                {kept ? "Let the old run go" : "Keep this run"}
              </button>
            </div>
            <div className="switch" role="group" aria-label="Charts">
              {(["time", "sweep"] as const).map((v) => (
                <button key={v} type="button" aria-pressed={view === v} onClick={() => setView(v)}>
                  {v === "time" ? "This run" : "Every setting of a slider"}
                </button>
              ))}
            </div>
            {view === "time" ? (
              <div className="plots">
                {opened.charts.map((c, i) => (
                  <Plot key={c.title} chart={c} kept={kept?.charts[i]} cursor={t} theme={theme} />
                ))}
              </div>
            ) : (
              source && <Sweep core={core} source={source} spec={opened.spec} params={params} readouts={frame.readouts} t={t} theme={theme} />
            )}
          </>
        )}
      </main>

      {opened && frame && (
        <aside>
          <section aria-label="Sliders">
            {opened.spec.params.map((p) => (
              <Slider key={p.id} p={p} value={value(p)} kept={keptParams ? (keptParams[p.id] ?? p.default) : undefined} change={(v) => setParams({ ...params, [p.id]: v })} />
            ))}
            {Object.keys(params).length > 0 && (
              <button type="button" className="quiet" onClick={() => setParams({})}>
                Reset the sliders
              </button>
            )}
          </section>
          <section aria-label="Readings">
            <dl className={ghost ? "two" : undefined}>
              {ghost && (
                <div>
                  <dt>Reading</dt>
                  <dd>now</dd>
                  <dd>kept</dd>
                </div>
              )}
              {frame.readouts.map((r, i) => (
                <div key={r.label}>
                  <dt>{r.label}</dt>
                  <dd>
                    {number(r.value)} <small>{r.unit}</small>
                  </dd>
                  {ghost && <dd className="muted">{number(ghost.readouts[i]?.value ?? 0)}</dd>}
                </div>
              ))}
            </dl>
          </section>
          <div className="switch" role="group" aria-label="About this scene">
            {TABS.map((name) => (
              <button key={name} type="button" aria-pressed={tab === name} onClick={() => setTab(name)}>
                {name}
                {name === "Laws" && <i className={broken ? "bad" : "good"}>{broken ? ` ${broken} fail` : ` ${opened.checks.length} ✓`}</i>}
              </button>
            ))}
          </div>
          {tab === "Explore" && (
            <>
              {equation && <div className="equation" dangerouslySetInnerHTML={{ __html: equation }} />}
              {opened.spec.challenge && source && (
                <Question
                  challenge={opened.spec.challenge}
                  ask={() => {
                    const c = opened.spec.challenge!;
                    const verdict = core.judge(source);
                    keep(c.from);
                    setParams({ ...c.from, ...c.to });
                    setT(0);
                    setPlaying(!calm);
                    remember(opened.spec.id);
                    return verdict;
                  }}
                  leave={() => keep(null)}
                />
              )}
              <section>
                <h2>Try this</h2>
                <ul className="explore">
                  {opened.spec.explore.map((e) => (
                    <li key={e}>{e}</li>
                  ))}
                </ul>
              </section>
            </>
          )}
          {tab === "Laws" && (
            <section>
              <p className="muted small">Measured on this run, with these slider settings.</p>
              <ul className="laws">
                {opened.checks.map((c) => (
                  <Law key={c.law} check={c} />
                ))}
              </ul>
            </section>
          )}
          {tab === "Lean" && (
            <section>
              {opened.spec.lean.map((l) => (
                <Lean key={l.name} lean={l} binding={bindings.decls[l.name]} />
              ))}
              {library && (
                <p className="muted small">
                  From {library.repo} at {library.commit.slice(0, 10)}: {library.stats.declarations.toLocaleString("en")} declarations. <a href="#library">Read them all</a>
                </p>
              )}
            </section>
          )}
        </aside>
      )}
      <dialog ref={help} aria-labelledby="keys">
        <h2 id="keys">Keyboard</h2>
        <dl>
          {KEYS.map(([key, does]) => (
            <div key={key}>
              <dt>
                <kbd>{key}</kbd>
              </dt>
              <dd>{does}</dd>
            </div>
          ))}
        </dl>
        <form method="dialog">
          <button type="submit">Close</button>
        </form>
      </dialog>
      <p className="toast" role="status">
        {note}
      </p>
    </div>
  );
}

export function App({ core, bindings }: { core: Core; bindings: Bindings }) {
  const theme = useTheme();
  const catalog = useMemo(() => core.catalog(), [core]);
  const route = useRoute();
  const live = route.id === LIVE;
  const spec = catalog.find((s) => s.id === route.id);
  const place = LIBRARY.exec(route.id);
  const onMap = MAP.exec(route.id);
  const title = place ? "Library" : onMap ? "Map" : spec?.title;

  useEffect(() => {
    document.title = title ? `${title} · GrandPhysics` : "GrandPhysics";
  }, [title]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && /^(INPUT|SELECT|TEXTAREA)$/.test(e.target.tagName);
      if (typing || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "/") {
        e.preventDefault();
        document.getElementById("search")?.focus();
      } else if (e.key === "g") location.hash = "";
      else if (e.key === "l") location.hash = "library";
      else if (e.key === "m") location.hash = "map";
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, []);

  const logo = theme.dark ? logoDark : logoLight;
  if (place) {
    return (
      <Suspense fallback={null}>
        <Library bindings={bindings} catalog={catalog} place={place[1] ?? ""} logo={logo} />
      </Suspense>
    );
  }
  if (onMap) {
    return (
      <Suspense fallback={null}>
        <MapPage core={core} bindings={bindings} catalog={catalog} theme={theme} place={onMap[1] ?? ""} logo={logo} />
      </Suspense>
    );
  }
  if (!live && !spec) return <Gallery core={core} catalog={catalog} theme={theme} logo={logo} declarations={bindings.libraries.reduce((n, l) => n + l.stats.declarations, 0)} />;
  return <Player key={route.id} core={core} bindings={bindings} catalog={catalog} theme={theme} id={route.id} initial={route.params} live={live} />;
}
