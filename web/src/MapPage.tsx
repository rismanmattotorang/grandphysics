import { useEffect, useMemo, useRef, useState } from "react";
import type { Bindings } from "./App";
import { type Area, Statement, rows, useFile } from "./Library";
import Words from "./Words";
import { type Atlas, CONCEPT, DECLARATION, DOC, type Link, SCENE, degree, find, kind, links, minor, open, read, seen, title } from "./atlas";
import type { Core, Spec } from "./core";
import { MapView, type Show } from "./mapview";
import type { Theme } from "./theme";

/** How many things the view around one of them shows. */
const AROUND = 60;
/** How many links of one relation are listed before "more". */
const FEW = 6;
const english = (n: number) => n.toLocaleString("en");
const address = (a: Atlas, from: number, to?: number) => `#map/${encodeURIComponent(a.words.ids[from]! + (to === undefined ? "" : `|${a.words.ids[to]!}`))}`;
const NAMES = ["declaration", "section", "scene", "concept"];

let loaded: Promise<Atlas> | null = null;

/** Reads the map once, and hands it to the core as well. A failed read is tried again. */
function load(core: Core): Promise<Atlas> {
  loaded ??= Promise.all([fetch("./data/map.bin"), fetch("./data/map.json")]).then(async ([bytes, words]) => {
    if (!bytes.ok || !words.ok || !words.headers.get("content-type")?.includes("json")) throw new Error("The map is missing.");
    const buffer = await bytes.arrayBuffer();
    const atlas = read(buffer, await words.json());
    if (!core.map(new Uint8Array(buffer))) throw new Error("The map is not whole.");
    return atlas;
  });
  loaded.catch(() => {
    loaded = null;
  });
  return loaded;
}

function Find({ atlas, label, onPick }: { atlas: Atlas; label: string; onPick: (i: number) => void }) {
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const hits = useMemo(() => find(atlas, query, 10), [atlas, query]);
  const id = label.replace(/\W/g, "");
  const pick = (i: number | undefined) => {
    if (i === undefined) return;
    setQuery("");
    onPick(i);
  };
  return (
    <div className="pick">
      <input
        type="search"
        id={label.startsWith("Find") ? "search" : undefined}
        role="combobox"
        aria-expanded={hits.length > 0}
        aria-controls={id}
        aria-activedescendant={hits.length ? `${id}-${at}` : undefined}
        aria-label={label}
        placeholder={label}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setAt(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") pick(hits[at]);
          else if (e.key === "ArrowDown") setAt(Math.min(hits.length - 1, at + 1));
          else if (e.key === "ArrowUp") setAt(Math.max(0, at - 1));
          else if (e.key === "Escape") setQuery("");
          else return;
          e.preventDefault();
        }}
      />
      {query.trim() && (
        <ul id={id} role="listbox">
          {hits.map((i, k) => (
            <li key={i} id={`${id}-${k}`} role="option" aria-selected={k === at} onPointerDown={(e) => e.preventDefault()} onClick={() => pick(i)}>
              {title(atlas, i)} <small>{NAMES[kind(atlas, i)]}</small>
            </li>
          ))}
          {!hits.length && <li className="muted">Nothing has this name.</li>}
        </ul>
      )}
    </div>
  );
}

/** The links of a thing, one list for each relation. */
function Links({ atlas, thing }: { atlas: Atlas; thing: number }) {
  const [all, setAll] = useState<string | null>(null);
  const lists = useMemo(() => {
    const by = new Map<string, Link[]>();
    for (const l of links(atlas, thing)) {
      const word = atlas.words.relations[l.relation]![l.forward ? 0 : 1];
      by.set(word, [...(by.get(word) ?? []), l]);
    }
    // Helpers last, and the things with the most weight first.
    for (const l of by.values()) l.sort((p, q) => Number(minor(atlas, p.other)) - Number(minor(atlas, q.other)) || atlas.r[q.other]! - atlas.r[p.other]!);
    return [...by].sort((p, q) => p[1].length - q[1].length);
  }, [atlas, thing]);
  return lists.map(([word, list]) => (
    <section key={word}>
      <h3>
        {word[0]!.toUpperCase() + word.slice(1)} <small>{english(list.length)}</small>
      </h3>
      <ul className="ties">
        {list.slice(0, all === word ? 200 : FEW).map((l) => (
          <li key={`${l.other}:${l.line}`}>
            <a href={address(atlas, l.other)}>{title(atlas, l.other)}</a>
            {l.line > 0 && <small>{seen(atlas, l.forward ? thing : l.other, l.line)}</small>}
          </li>
        ))}
      </ul>
      {list.length > FEW && all !== word && (
        <button type="button" className="quiet small" onClick={() => setAll(word)}>
          Show {list.length > 200 ? "200 of them" : `all ${list.length}`}
        </button>
      )}
    </section>
  ));
}

function Thing({ atlas, thing, bindings, catalog }: { atlas: Atlas; thing: number; bindings: Bindings; catalog: Spec[] }) {
  const areas = useFile<Area[]>("./data/library.json").data;
  const name = title(atlas, thing);
  const is = kind(atlas, thing);
  const row = useMemo(() => {
    if (is !== DECLARATION || !areas) return undefined;
    for (const a of areas) for (const r of rows(a)) if (r.name === name) return r;
    return undefined;
  }, [areas, name, is]);
  const scene = is === SCENE ? catalog.find((s) => `scene:${s.id}` === atlas.words.ids[thing]) : undefined;
  const from = atlas.words.files[atlas.words.at[thing]![0]]!;
  const depth = atlas.depth[thing]!;
  return (
    <>
      <p className="muted small">
        {NAMES[is]![0]!.toUpperCase() + NAMES[is]!.slice(1)} in {atlas.words.groups[atlas.group[thing]!]!.name}, {english(degree(atlas, thing))} links
        {is === DECLARATION && depth > 0 && `, ${depth} ${depth === 1 ? "step" : "steps"} above the ground`}
        {open(atlas, thing) && ". Its proof has a gap"}.
      </p>
      {scene && (
        <>
          <Words text={scene.idea} />
          <a className="button" href={`#${scene.id}`}>
            Play the scene
          </a>
        </>
      )}
      {is === CONCEPT && (
        <a href={from} target="_blank" rel="noreferrer">
          The concept at PhySH
        </a>
      )}
      {is === DOC && <p className="small">{seen(atlas, thing, atlas.words.at[thing]![1])}</p>}
      {row && (
        <details className="lean">
          <summary>Statement and source</summary>
          <Statement row={row} bindings={bindings} scenes={catalog.filter((s) => s.lean.some((l) => l.name === name))} map={false} />
        </details>
      )}
    </>
  );
}

export default function MapPage({ core, bindings, catalog, theme, place, logo }: { core: Core; bindings: Bindings; catalog: Spec[]; theme: Theme; place: string; logo: string }) {
  const [atlas, setAtlas] = useState<Atlas | null>(null);
  const [failed, setFailed] = useState(false);
  const [show, setShow] = useState<Show>("groups");
  const [close, setClose] = useState(false);
  const back = useRef<HTMLCanvasElement>(null);
  const front = useRef<HTMLCanvasElement>(null);
  const view = useRef<MapView | null>(null);

  useEffect(() => {
    let current = true;
    load(core).then(
      (a) => current && setAtlas(a),
      () => current && setFailed(true),
    );
    return () => {
      current = false;
    };
  }, [core]);

  const [from, to] = place.split("|");
  const chosen = atlas && from ? (atlas.index.get(from) ?? null) : null;
  const goal = atlas && to ? (atlas.index.get(to) ?? null) : null;
  const way = useMemo(() => (chosen !== null && goal !== null ? core.way(chosen, goal) : undefined), [core, chosen, goal]);
  const path = useMemo(() => (chosen !== null && way ? [chosen, ...way.map((s) => s.to)] : []), [chosen, way]);
  const around = useMemo(() => (close && chosen !== null && !path.length ? core.around(chosen, AROUND) : null), [core, close, chosen, path]);
  const gaps = useMemo(() => (atlas ? atlas.flags.reduce((n, _, i) => n + Number(open(atlas, i)), 0) : 0), [atlas]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new theme is set below, and needs no new view
  useEffect(() => {
    if (!atlas || !back.current || !front.current) return;
    const v = new MapView(back.current, front.current, atlas, theme);
    view.current = v;
    v.onChoose = (thing, twice) => {
      if (twice) setClose(true);
      location.hash = thing === null ? "map" : address(atlas, thing).slice(1);
    };
    return () => {
      v.destroy();
      view.current = null;
    };
  }, [atlas]);
  useEffect(() => view.current?.setTheme(theme), [theme, atlas]);
  useEffect(() => view.current?.setShow(show), [show, atlas]);
  useEffect(() => view.current?.setScope({ chosen, path, around }), [chosen, path, around, atlas]);

  const unknown = atlas && ((from && chosen === null) || (to && goal === null));
  return (
    <main className="map">
      <div className="ground">
        <canvas ref={back} aria-hidden="true" />
        {/* biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys move the map */}
        <canvas ref={front} tabIndex={0} role="img" aria-label="Map of the library. The panel beside it says the same in words. Arrow keys move, plus and minus zoom, 0 shows everything." />
        <header>
          <a href="#" aria-label="GrandPhysics, all scenes">
            <img src={logo} alt="" className="logo" width="176" height="32" />
          </a>
          {atlas && <Find atlas={atlas} label="Find a theorem, a scene or a concept" onPick={(i) => (location.hash = address(atlas, i).slice(1))} />}
        </header>
        {!atlas && !failed && <p className="wait muted">Reading the map.</p>}
        {failed && (
          <p className="wait error" role="alert">
            The map is not part of this copy of the player. Clone PhysLib with <code>gp repo update physlib</code>, then run <code>gp export</code>.
          </p>
        )}
        {atlas && (
          <div className="tools">
            {around ? (
              <button type="button" className="plain" onClick={() => setClose(false)}>
                Back to the whole map
              </button>
            ) : (
              <select aria-label="What the colors mean" value={show} onChange={(e) => setShow(e.target.value as Show)}>
                <option value="groups">Color by group</option>
                <option value="depth">Color by height above the ground</option>
                {gaps > 0 && <option value="open">Show proofs with a gap ({gaps})</option>}
              </select>
            )}
            <button type="button" className="plain" aria-label="Zoom in" onClick={() => view.current?.zoom(1.5, undefined, undefined, true)}>
              +
            </button>
            <button type="button" className="plain" aria-label="Zoom out" onClick={() => view.current?.zoom(1 / 1.5, undefined, undefined, true)}>
              −
            </button>
            <button type="button" className="plain" onClick={() => view.current?.fit()}>
              Show all
            </button>
          </div>
        )}
      </div>
      <aside aria-live="polite">
        {atlas && chosen === null && (
          <>
            <h1>The map of the library</h1>
            <p>
              {english(atlas.n)} things and {english(atlas.to.length)} links between them. What uses each other stands together. Each group is named after the folder that holds most of it.
            </p>
            {unknown && <p className="error">Nothing on the map is called {from}.</p>}
            <p className="muted">Choose a point to see what it rests on and what rests on it, each with the line that shows it. Choose it twice to look around it. Then ask how it is connected with something else.</p>
            <h2>Start from a scene</h2>
            <ul className="ties">
              {catalog.slice(0, 8).map((s) => (
                <li key={s.id}>
                  <a href={`#map/${encodeURIComponent(`scene:${s.id}`)}`}>{s.title}</a>
                </li>
              ))}
            </ul>
            <h2>The largest groups</h2>
            <ol className="ties">
              {atlas.words.groups.slice(0, 12).map((g) => (
                <li key={g.name}>
                  {g.name} <small>{english(g.size)} things</small>
                </li>
              ))}
            </ol>
          </>
        )}
        {atlas && chosen !== null && (
          <>
            <h1 className="name">{title(atlas, chosen)}</h1>
            {path.length > 0 && goal !== null ? (
              <>
                <h2>How it is connected with {title(atlas, goal)}</h2>
                <ol className="way">
                  {way!.map((s, k) => {
                    const before = path[k]!;
                    return (
                      <li key={s.to}>
                        {atlas.words.relations[s.relation]![s.forward ? 0 : 1]} <a href={address(atlas, s.to)}>{title(atlas, s.to)}</a>
                        {s.line > 0 && <small>{seen(atlas, s.forward ? before : s.to, s.line)}</small>}
                      </li>
                    );
                  })}
                </ol>
                <p className="muted small">The way goes along links that were read from the source. It avoids things that nearly everything uses, because they explain little.</p>
                <a href={address(atlas, chosen)}>Back to {title(atlas, chosen)}</a>
              </>
            ) : (
              <>
                {goal !== null && <p className="error">No links connect it with {title(atlas, goal)}.</p>}
                <Thing key={chosen} atlas={atlas} thing={chosen} bindings={bindings} catalog={catalog} />
                <p className="links">
                  <button type="button" className={`plain${around ? " on" : ""}`} aria-pressed={!!around} onClick={() => setClose(!close)}>
                    Look around it
                  </button>
                </p>
                <Find atlas={atlas} label="How is it connected with …" onPick={(i) => (location.hash = address(atlas, chosen, i).slice(1))} />
                <Links key={`l${chosen}`} atlas={atlas} thing={chosen} />
              </>
            )}
          </>
        )}
      </aside>
    </main>
  );
}
