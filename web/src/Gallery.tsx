import { useEffect, useMemo, useRef, useState } from "react";
import type { Core, Frame, Panel, Point, Spec } from "./core";
import { DOMAINS } from "./domains";
import { answered } from "./progress";
import { Stage } from "./Stage";
import type { Theme } from "./theme";

/** The first panel without its frame, or the particles of a box seen at an angle. */
function picture(frame: Frame): Panel {
  const first = frame.panels[0];
  if (first && !frame.cloud?.length) return { ...first, title: "", axes: null };
  const pts = (frame.cloud ?? []).map(([x, y, z]): Point => [x - 0.5 + 0.35 * (z - 0.5), y - 0.5 + 0.2 * (z - 0.5)]);
  return { title: "", axes: null, equal: true, view: [-0.9, -0.7, 0.9, 0.7], prims: [{ k: "dots", pts, r: 2, ink: "primary" }] };
}

/** Opens its scene when it scrolls into view, and plays while it is pointed at or focused. */
function Card({ core, spec, theme }: { core: Core; spec: Spec; theme: Theme }) {
  const ref = useRef<HTMLAnchorElement>(null);
  const [scene, setScene] = useState<number | null>(null);
  const [active, setActive] = useState(false);
  const [t, setT] = useState(0.3 * spec.duration);
  useEffect(() => {
    let slot: number | null = null;
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry?.isIntersecting || slot !== null) return;
      slot = core.open({ id: spec.id }, {}).scene;
      setScene(slot);
    }, { rootMargin: "200px" });
    if (ref.current) observer.observe(ref.current);
    return () => {
      observer.disconnect();
      if (slot !== null) core.close(slot);
    };
  }, [core, spec.id]);
  useEffect(() => {
    if (!active) return;
    let last = performance.now();
    let id = requestAnimationFrame(function tick(now) {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      setT((t) => (t + dt) % spec.duration);
      id = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(id);
  }, [active, spec.duration]);
  const panel = useMemo(() => (scene === null ? null : picture(core.frame(scene, t))), [core, scene, t]);
  const on = () => setActive(true);
  const off = () => setActive(false);
  return (
    <a ref={ref} className="card" href={`#${spec.id}`} onPointerEnter={on} onPointerLeave={off} onFocus={on} onBlur={off}>
      <div className="preview" aria-hidden="true">{panel && <Stage panel={panel} theme={theme} label="" />}</div>
      <h3>
        {spec.title}
        {answered(spec.id) && <span className="done" title="You answered its question">✓</span>}
      </h3>
      <p>{spec.idea}</p>
    </a>
  );
}

/** Every word of the query must appear somewhere in the scene. */
export function matches(spec: Spec, query: string): boolean {
  const text = [spec.title, spec.idea, DOMAINS[spec.domain], ...spec.explore, ...spec.lean.map((l) => l.name)].join(" ").toLowerCase();
  return query.toLowerCase().split(/\s+/).every((w) => text.includes(w));
}

export function Gallery({ core, catalog, theme, logo }: { core: Core; catalog: Spec[]; theme: Theme; logo: string }) {
  const [query, setQuery] = useState("");
  const shown = catalog.filter((s) => matches(s, query));
  const domains = Object.keys(DOMAINS).filter((d) => shown.some((s) => s.domain === d));
  const theorems = new Set(catalog.flatMap((s) => s.lean.map((l) => l.name))).size;
  return (
    <main className="gallery">
      <header>
        <img src={logo} alt="GrandPhysics" className="logo" width="176" height="32" />
        <h1>Pick a law and push on it</h1>
        <p>
          {catalog.length} simulations stand on {theorems} Lean declarations. Predict, run, and compare what you expected with what is proved.
        </p>
        <input type="search" id="search" placeholder="Search scenes and theorems" aria-label="Search scenes and theorems" value={query} onChange={(e) => setQuery(e.target.value)} />
      </header>
      {domains.map((d) => (
        <section key={d} aria-labelledby={`d-${d}`}>
          <h2 id={`d-${d}`}>{DOMAINS[d]}</h2>
          <div className="cards">
            {shown.filter((s) => s.domain === d).map((s) => <Card key={s.id} core={core} spec={s} theme={theme} />)}
          </div>
        </section>
      ))}
      {shown.length === 0 && <p className="muted">No scene matches. Try “energy”, “wave” or the name of a theorem.</p>}
    </main>
  );
}
