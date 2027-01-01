import { useEffect, useMemo, useState } from "react";
import type { Binding, Bindings } from "./App";
import type { Spec } from "./core";
import Words from "./Words";

/** `t` marks a lemma or theorem, `d` a definition or anything else. */
interface Module {
  module: string;
  names: string[];
  kinds: string;
}

interface Area {
  repo: string;
  id: string;
  title: string;
  modules: Module[];
}

interface Decl extends Omit<Binding, "path" | "source"> {
  name: string;
  end: number;
  sorry?: boolean;
  private?: boolean;
  /** Position in the notes of the file. */
  section?: number;
  /** Declarations that the statement mentions. */
  uses?: string[];
}

interface File {
  path: string;
  about: string;
  authors: string;
  notes: string[];
  source: string;
  decls: Decl[];
}

type Full = Record<string, File>;

interface Row {
  area: Area;
  module: string;
  name: string;
  theorem: boolean;
  /** Position in the module, since a private name can occur twice. */
  at: number;
}

const PAGE = 100;
/** Longer proofs start folded. */
const SHORT = 24;
const files = new Map<string, Promise<unknown>>();

/** Each file is read once. A failed read is tried again. */
function read<T>(path: string): Promise<T> {
  const old = files.get(path);
  if (old) return old as Promise<T>;
  const fresh = fetch(path).then((r) => {
    if (!r.ok || !r.headers.get("content-type")?.includes("json")) throw new Error(`${path} is missing`);
    return r.json() as Promise<T>;
  });
  files.set(path, fresh);
  fresh.catch(() => files.delete(path));
  return fresh;
}

function useFile<T>(path: string | null) {
  const [state, set] = useState<{ data: T | null; failed: boolean }>({ data: null, failed: false });
  useEffect(() => {
    if (!path) return;
    let current = true;
    set({ data: null, failed: false });
    read<T>(path).then(
      (data) => current && set({ data, failed: false }),
      () => current && set({ data: null, failed: true }),
    );
    return () => {
      current = false;
    };
  }, [path]);
  return state;
}

const rows = (area: Area): Row[] => area.modules.flatMap((m) => m.names.map((name, at) => ({ area, module: m.module, name, theorem: m.kinds[at] === "t", at })));
const count = (area: Area) => area.modules.reduce((n, m) => n + m.names.length, 0);
const english = (n: number) => n.toLocaleString("en");

function Statement({ row, bindings, scenes }: { row: Row; bindings: Bindings; scenes: Spec[] }) {
  const { data, failed } = useFile<Full>(`./data/library/${row.area.id}.json`);
  const file = data?.[row.module];
  const d = file?.decls[row.at];
  const library = bindings.libraries.find((l) => l.repo === row.area.repo);
  if (failed) return <p className="error">This part of the library could not be read. Close the line and open it again.</p>;
  if (!d || !file) return <p className="muted">Reading the statement.</p>;
  const section = d.section === undefined ? "" : file.notes[d.section];
  const lines = d.end - d.line + 1;
  return (
    <>
      <h4>Statement</h4>
      <pre>{`${d.private ? "private " : ""}${d.kind} ${d.name} ${d.signature}`}</pre>
      <h4>Explanation</h4>
      {d.doc ? <Words text={d.doc} /> : <p className="muted">Its author left no note on it{section || file.about ? ". This is where it stands." : "."}</p>}
      {d.sorry && <p className="error">Its proof has a gap (sorry), so do not count it as proved.</p>}
      {!d.doc && section && <Words text={section} />}
      {file.about && (
        <details className="about" open={!d.doc && !section}>
          <summary>What this file is about</summary>
          <Words text={file.about} />
        </details>
      )}
      {d.uses && (
        <p className="small uses">
          The statement uses{" "}
          {d.uses.map((name) => (
            <a key={name} href={`#library/${encodeURIComponent(name)}`}>
              <code>{name}</code>
            </a>
          ))}
        </p>
      )}
      <h4>Source</h4>
      <details className="source" open={lines <= SHORT}>
        <summary>
          {file.path}, {lines === 1 ? `line ${d.line}` : `lines ${d.line} to ${d.end}`}
        </summary>
        <pre>{file.source.split("\n").slice(d.line - 1, d.end).join("\n")}</pre>
        {file.authors && <p className="small muted">Written by {file.authors}. See the file for its license.</p>}
      </details>
      <p className="links">
        {scenes.map((s) => (
          <a key={s.id} href={`#${s.id}`}>
            See it move: {s.title}
          </a>
        ))}
        {library?.url.startsWith("https://github.com/") && (
          <a href={`${library.url}/blob/${library.commit}/${file.path}#L${d.line}-L${d.end}`} target="_blank" rel="noreferrer">
            Open it on GitHub
          </a>
        )}
      </p>
    </>
  );
}

function Line({ row, bindings, scenes, start }: { row: Row; bindings: Bindings; scenes: Spec[]; start: boolean }) {
  const [open, setOpen] = useState(start);
  return (
    <details className="lean" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <code>{row.name}</code> <small>{row.theorem ? "theorem" : "definition"}</small>
        {scenes.length > 0 && <small className="done">has a scene</small>}
      </summary>
      {open && <Statement row={row} bindings={bindings} scenes={scenes} />}
    </details>
  );
}

/** Everything in the libraries, whether a scene draws it or not. `place` is an area or the name of a declaration. */
export default function Library({ bindings, catalog, place, logo }: { bindings: Bindings; catalog: Spec[]; place: string; logo: string }) {
  const { data: areas, failed } = useFile<Area[]>("./data/library.json");
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<"all" | "theorem" | "definition">("all");
  const [limit, setLimit] = useState(PAGE);
  useEffect(() => setLimit(PAGE), [query, kind, place]);
  useEffect(() => setQuery(""), [place]);

  const scenes = useMemo(() => {
    const by = new Map<string, Spec[]>();
    for (const s of catalog) for (const l of s.lean) by.set(l.name, [...(by.get(l.name) ?? []), s]);
    return by;
  }, [catalog]);
  const all = useMemo(() => areas?.flatMap(rows) ?? [], [areas]);
  const area = areas?.find((a) => a.id === place);
  const named = useMemo(() => (area || !place ? [] : all.filter((r) => r.name === place)), [all, area, place]);

  const shown = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const base = area ? rows(area) : named.length && !words.length ? named : all;
    const hits = base.filter((r) => {
      if (kind !== "all" && r.theorem !== (kind === "theorem")) return false;
      const text = `${r.name} ${r.module}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
    // Short names are the central ones: `Hamiltonian` before `Hamiltonian.foo_bar_baz`.
    return words.length ? hits.sort((a, b) => a.name.length - b.name.length) : hits;
  }, [all, area, kind, named, query]);

  // One repository can hold several libraries, as PhysLib does.
  const parts = [...new Set(areas?.flatMap((a) => a.modules.map((m) => m.module.split(".")[0])))].filter((p) => /^[A-Z]/.test(p));
  const areaScenes = (a: Area) => new Set(rows(a).flatMap((r) => scenes.get(r.name) ?? []));
  return (
    <main className="gallery library">
      <header>
        <a href="#" aria-label="GrandPhysics, all scenes">
          <img src={logo} alt="" className="logo" width="176" height="32" />
        </a>
        <h1>Read the whole library</h1>
        <p>
          {areas ? `${english(all.length)} declarations of ${parts.join(", ").replace(/, ([^,]*)$/, " and $1")}, as they stand in the source.` : "The declarations behind the scenes, and all the others."}{" "}
          Most of them are steps of proofs, with nothing to draw. {english(scenes.size)} have a scene.
        </p>
        <div className="find">
          <input type="search" id="search" placeholder={area ? `Search in ${area.title}` : "Search every declaration"} aria-label="Search declarations" value={query} onChange={(e) => setQuery(e.target.value)} />
          <select aria-label="Kind" value={kind} onChange={(e) => setKind(e.target.value as typeof kind)}>
            <option value="all">Everything</option>
            <option value="theorem">Theorems</option>
            <option value="definition">Definitions</option>
          </select>
        </div>
      </header>
      {failed && (
        <p className="error" role="alert">
          The library is not part of this copy of the player. Clone PhysLib with <code>gp repo update physlib</code>, then run <code>gp export</code>.
        </p>
      )}
      {!areas && !failed && <p className="muted">Reading the list of declarations.</p>}
      {areas && !area && !query && !named.length && (
        <section aria-labelledby="areas">
          <h2 id="areas">Areas</h2>
          {place && <p className="muted">No area or declaration is called {place}.</p>}
          <ul className="areas">
            {areas.map((a) => {
              const n = areaScenes(a).size;
              return (
                <li key={a.id}>
                  <a href={`#library/${a.id}`}>{a.title}</a>
                  <small>
                    {english(count(a))} declarations{n > 0 && `, ${n} ${n === 1 ? "scene" : "scenes"}`}
                  </small>
                </li>
              );
            })}
          </ul>
        </section>
      )}
      {areas && (area || query || named.length > 0) && (
        <section aria-labelledby="found">
          <h2 id="found">{area?.title ?? (query ? "Found" : place)}</h2>
          <p className="muted small" role="status">
            {english(shown.length)} {shown.length === 1 ? "declaration" : "declarations"}
            {(area || place) && (
              <>
                . <a href="#library">All areas</a>
              </>
            )}
          </p>
          <div>
            {shown.slice(0, limit).map((r, i) => (
              <div key={`${r.module}:${r.at}`}>
                {!query && shown[i - 1]?.module !== r.module && <h3>{r.module}</h3>}
                <Line row={r} bindings={bindings} scenes={scenes.get(r.name) ?? []} start={named.length > 0 && !query} />
              </div>
            ))}
          </div>
          {shown.length > limit && (
            <button type="button" className="plain more" onClick={() => setLimit(limit + 5 * PAGE)}>
              Show more
            </button>
          )}
        </section>
      )}
    </main>
  );
}
