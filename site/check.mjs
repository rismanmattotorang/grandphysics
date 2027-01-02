// Tests a published copy of the website: every internal link, the files it plays, and the simulator in a browser.
//   node site/check.mjs https://rismanmattotorang.github.io/grandphysics/
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const { chromium } = createRequire(new URL("../web/package.json", import.meta.url))("playwright");
const base = new URL(`${process.argv[2]}/`.replace(/\/+$/, "/"));
const problems = [];

// Follow links and sources from the front page through every page below the base address.
const seen = new Set();
const queue = [base.href];
while (queue.length) {
  const url = queue.pop();
  if (seen.has(url)) continue;
  seen.add(url);
  const r = await fetch(url);
  const type = r.headers.get("content-type") ?? "";
  if (!r.ok) problems.push(`${r.status} ${url}`);
  const text = type.includes("text/html") ? await r.text() : void (await r.body?.cancel());
  for (const [, to] of (text ?? "").matchAll(/(?:href|src|poster)="([^"]+)"/g)) {
    const next = new URL(to, r.url);
    next.hash = next.search = "";
    if (next.href.startsWith(base.href)) queue.push(next.href);
  }
}
for (const need of ["play/gp.wasm", "play/data/bindings.json", "grandphysics.pdf", "media/film.mp4", "media/film.vtt", "media/poster.jpg", "media/ask.jpg", "docs/agents.html"])
  if (!(await fetch(new URL(need, base), { method: "HEAD" })).ok) problems.push(`missing ${need}`);

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.on("pageerror", (e) => problems.push(e.message));
  page.on("console", (m) => m.type() === "error" && problems.push(m.text()));

  await page.goto(base.href);
  await page.locator(".desk .name", { hasText: "Orbits" }).waitFor();
  assert.equal(await page.locator(".grid a").count(), 46, "the front page shows 46 scenes");
  const picture = () => page.locator(".panels canvas").first().evaluate((c) => c.toDataURL());
  const before = await picture();
  await page.waitForTimeout(500);
  assert.notEqual(await picture(), before, "the front page simulation moves");
  await page.getByRole("tab", { name: "Two charges" }).click();
  await page.locator(".laws .ok").nth(1).waitFor();

  await page.goto(new URL("play/#orbit", base).href);
  await page.locator(".guess").first().click();
  await page.locator(".guess.right").waitFor();
  assert.equal(await page.locator(".switch .bad").count(), 0, "every law holds");

  await page.goto(new URL("#film", base).href);
  const length = await page.locator("video").evaluate((v) => new Promise((done) => {
    v.preload = "metadata";
    v.onloadedmetadata = () => done(v.duration);
    v.querySelector("source").onerror = () => done(0);
    setTimeout(() => done(v.duration || -1), 15000);
    v.load();
  }));
  // The open-source Chromium has no H.264 decoder and reports 0, so only the download counts there.
  console.log(`film: ${length > 0 ? `${length.toFixed(1)} s` : "downloads, this browser cannot decode it"}`);
} finally {
  await browser.close();
}
assert.deepEqual(problems.filter((p) => !/film\.mp4/.test(p) || /^\d|missing/.test(p)), []);
console.log(`${seen.size} addresses answer. The simulator and the player work.`);
