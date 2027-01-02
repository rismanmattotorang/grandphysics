// Turns the Markdown that people read on GitHub into the pages of the website.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const { Marked } = createRequire(new URL("../web/package.json", import.meta.url))("marked");
const at = (path) => new URL(path, import.meta.url);
const REPO = "https://github.com/rismanmattotorang/grandphysics";
const PAGES = [
  ["index", "Start", "docs/guide/start.md"],
  ["player", "Use the player", "docs/guide/player.md"],
  ["ide", "Use the IDE", "docs/guide/ide.md"],
  ["teach", "Teach with it", "docs/guide/teach.md"],
  ["research", "Explore with it", "docs/guide/research.md"],
  ["scene-files", "Write a scene", "docs/guide/scene-files.md"],
  ["agents", "Work with agents", "docs/guide/agents.md"],
  ["libraries", "Lean libraries", "docs/guide/libraries.md"],
  ["specification", "Specification", "SPECS.md"],
];
const page = new Map(PAGES.map(([slug, , source]) => [source, slug]));

/** A link between sources becomes a link between pages. Other files open on GitHub. */
function link(href, source) {
  if (/^([a-z]+:|#)/.test(href)) return href;
  const url = new URL(href, `file:///${source}`);
  const path = url.pathname.slice(1);
  if (path === "paper/main.pdf") return "../grandphysics.pdf";
  return page.has(path) ? `./${page.get(path)}.html${url.hash}` : `${REPO}/blob/main/${path}${url.hash}`;
}
const slug = (text) => text.toLowerCase().replace(/<[^>]+>|&[a-z#0-9]+;/g, "").replace(/[^\w\- ]/g, "").trim().replaceAll(" ", "-");

const shell = readFileSync(at("index.html"), "utf8");
const cut = (from, to) => shell.slice(shell.indexOf(from), shell.indexOf(to) + to.length);
const up = (html) => html.replaceAll('"./', '"../').replaceAll('href="#', 'href="../#');
const header = up(cut('<header class="bar">', "</header>"));
const footer = up(cut("<footer>", "</footer>"));

rmSync(at("docs/"), { recursive: true, force: true });
mkdirSync(at("docs/"));
// The guide shows the same pictures as the README.
cpSync(at("../docs/images/"), at("public/images/"), { recursive: true, filter: (f) => !/\.(gif|svg)$/.test(f) });
for (const [name, title, source] of PAGES) {
  const marked = new Marked({
    renderer: {
      heading({ tokens, depth }) {
        const text = this.parser.parseInline(tokens);
        return `<h${depth} id="${slug(text)}">${text}</h${depth}>\n`;
      },
    },
    walkTokens(token) {
      if (token.type === "link") token.href = link(token.href, source);
      if (token.type === "image") token.href = `../images/${token.href.split("/").pop()}`;
    },
    hooks: { postprocess: (html) => html.replaceAll("<table>", '<div class="wide" tabindex="0"><table>').replaceAll("</table>", "</table></div>").replaceAll("<pre>", '<pre tabindex="0">') },
  });
  const nav = PAGES.map(([n, t]) => `<a href="./${n}.html"${n === name ? ' aria-current="page"' : ""}>${t}</a>`).join("");
  writeFileSync(
    at(`docs/${name}.html`),
    `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} · GrandPhysics</title>
<meta name="description" content="GrandPhysics documentation: ${title}.">
<link rel="icon" href="../media/mark.svg">
<script type="module" src="../main.ts"></script>
</head>
<body>
<a class="skip" href="#content">Skip to content</a>
${header}
<div class="docs"><nav aria-label="Documentation">${nav}</nav>
<main id="content">${marked.parse(readFileSync(at(`../${source}`), "utf8"))}</main></div>
${footer}
</body>
</html>
`,
  );
}
