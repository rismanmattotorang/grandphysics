import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "katex/dist/katex.min.css";
import { createRoot } from "react-dom/client";
import { App, type Bindings } from "./App";
import { Core } from "./core";
import "./style.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no root element");

async function bindings(): Promise<Bindings> {
  const r = await fetch("./data/bindings.json").catch(() => null);
  // Scenes play without the Lean index; only the source excerpts are missing.
  return r?.ok ? ((await r.json()) as Bindings) : { libraries: [], decls: {} };
}

Promise.all([Core.load(), bindings()]).then(
  ([core, b]) => createRoot(root).render(<App core={core} bindings={b} />),
  (e: unknown) => {
    root.textContent = e instanceof Error ? e.message : String(e);
  },
);
