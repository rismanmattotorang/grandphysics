// Run from web/, whose node_modules it uses: npm run site
import { readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL(".", import.meta.url));
const docs = readdirSync(`${root}docs`).filter((f) => f.endsWith(".html"));

export default {
  root,
  base: "./",
  publicDir: "public",
  resolve: { alias: { "@fontsource": `${root}../web/node_modules/@fontsource` } },
  server: { fs: { allow: [`${root}..`] } },
  build: { emptyOutDir: true, rollupOptions: { input: [`${root}index.html`, ...docs.map((f) => `${root}docs/${f}`)] } },
};
