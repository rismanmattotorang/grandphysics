// Drives the built player in a real browser: every scene, both themes, the keyboard and a phone.
// Needs `npm run build` first, and Playwright with a Chromium.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");
const port = 4799;
const url = `http://127.0.0.1:${port}/`;
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", String(port), "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
const problems = [];
try {
  for (let i = 0; i < 50 && !(await fetch(url).catch(() => null)); i++) await new Promise((r) => setTimeout(r, 200));
  const page = await browser.newPage({ viewport: { width: 1360, height: 860 } });
  page.on("pageerror", (e) => problems.push(e.message));
  page.on("console", (m) => m.type() === "error" && problems.push(m.text()));
  const hash = () => page.evaluate(() => location.hash);
  const overflow = () => page.evaluate(() => document.documentElement.scrollWidth - innerWidth);

  // The gallery finds scenes by topic and by theorem.
  await page.goto(url);
  await page.locator(".card").first().waitFor();
  const ids = await page.$$eval(".card", (a) => a.map((c) => c.getAttribute("href")));
  assert(ids.length >= 20, `${ids.length} scenes`);
  await page.keyboard.press("/");
  await page.keyboard.type("virial");
  assert.equal(await page.locator(".card").count(), 1);

  // Every question gets an answer, and every law holds before and after it.
  for (const id of ids) {
    await page.goto(url + id);
    await page.locator(`nav a[aria-current][href="${id}"]`).waitFor();
    await page.locator(".guess").first().click();
    await page.locator(".guess.right").waitFor();
    assert.equal(await page.locator(".switch .bad").count(), 0, `${id} breaks a law`);
    await page.locator(".two").waitFor();
  }

  // The keyboard does everything.
  await page.goto(`${url}#orbit?e=0.3`);
  await page.locator(".stage").first().waitFor();
  const time = () => page.locator(".transport input").inputValue().then(Number);
  await page.keyboard.press(" ");
  const before = await time();
  await page.keyboard.press("ArrowRight");
  assert((await time()) > before, "the arrow key steps forward");
  await page.keyboard.press("k");
  await page.locator("button.on").waitFor();
  await page.keyboard.press("]");
  await page.locator("h1", { hasText: "Changing orbit" }).waitFor();
  await page.keyboard.press("?");
  await page.locator("dialog[open]").waitFor();
  await page.keyboard.press("Escape");
  await page.keyboard.press("g");
  await page.locator(".gallery").waitFor();

  // A link that is followed just as the address is about to take up the sliders still wins.
  for (let wait = 285; wait < 302; wait++) {
    await page.goto(`${url}#orbit`);
    await page.locator('nav a[aria-current][href="#orbit"]').waitFor();
    await page.locator(".slider input").nth(2).press("ArrowRight");
    await page.evaluate((ms) => new Promise((done) => setTimeout(() => {
      location.hash = "piston";
      for (const end = performance.now() + 20; performance.now() < end; );
      done();
    }, ms)), wait);
    await page.locator('nav a[aria-current][href="#piston"]').waitFor({ timeout: 5000 });
  }

  // Links carry the sliders, and a sweep runs to the end.
  await page.goto(`${url}#orbit?e=0.3`);
  await page.locator(".slider input").nth(2).press("ArrowRight");
  await page.waitForFunction(() => /e=0\.3[1-9]/.test(location.hash));
  await page.getByText("Every setting of a slider").click();
  await page.getByText(/Every law held in all 31 runs/).waitFor();
  console.log(await hash());

  // Every declaration can be read, also those without a scene, and leads to its scene if it has one.
  await page.goto(url);
  await page.locator(".card").first().waitFor();
  await page.keyboard.press("l");
  await page.locator(".areas li").first().waitFor();
  const listed = await page.$$eval(".areas:not(.topics) small", (a) => a.reduce((n, s) => n + parseInt(s.textContent.replaceAll(",", "")), 0));
  const { libraries } = await (await fetch(`${url}data/bindings.json`)).json();
  assert.equal(listed, libraries.reduce((n, l) => n + l.stats.declarations, 0), "the areas hold every declaration");
  await page.keyboard.press("/");
  await page.keyboard.type("hydrogenatom energylevel_eq");
  await page.locator(".lean summary").first().click();
  await page.locator(".lean pre", { hasText: "rydbergEnergy" }).first().waitFor();
  await page.locator(".lean a", { hasText: "See it move" }).first().click();
  await page.locator("h1", { hasText: "Hydrogen" }).waitFor();
  await page.goto(`${url}#library/${encodeURIComponent("Sᵥₙ_le_log_d")}`);
  await page.locator(".lean pre", { hasText: "Real.log" }).first().waitFor();
  await page.locator(".lean h4", { hasText: "Explanation" }).waitFor();
  await page.locator(".source pre", { hasText: ":=" }).first().waitFor({ state: "attached" });
  // A theorem leads to what uses it, and to its topics. A topic leads to its theorems and its scenes.
  await page.goto(`${url}#library/${encodeURIComponent("CondensedMatter.TightBindingChain")}`);
  await page.locator(".uses", { hasText: /^Used by .* and \d+ more$/ }).waitFor();
  await page.locator(".uses a", { hasText: "Tight-binding model" }).click();
  await page.locator("h2", { hasText: "Tight-binding model" }).waitFor();
  await page.locator(".uses a", { hasText: "See it move" }).first().waitFor();
  const topics = await (await fetch(`${url}data/topics.json`)).json();
  const topic = topics.find((t) => t.id === "tight-binding-model");
  await page.locator(".muted", { hasText: topic.names.length.toLocaleString("en") }).first().waitFor();
  // Every declaration of every area has a statement, its source, and the section or file it stands in.
  const list = await (await fetch(`${url}data/library.json`)).json();
  let bare = 0;
  for (const a of list) {
    const full = await (await fetch(`${url}data/library/${a.id}.json`)).json();
    for (const m of a.modules) {
      const f = full[m.module];
      const lines = f.source.split("\n");
      assert.equal(f.decls.length, m.names.length, m.module);
      f.decls.forEach((d, i) => {
        assert.equal(d.name, m.names[i]);
        const source = lines.slice(d.line - 1, d.end).join("\n");
        assert(source.includes(d.name.split(".").at(-1)) && source.includes(d.kind), `${d.name} has the wrong source`);
        bare += !(d.doc || f.notes[d.section] || f.about || d.uses);
      });
    }
  }
  console.log(`${bare} declarations have no note of any kind in the source.`);
  const areas = await page.goto(`${url}#library`).then(() => page.locator(".areas:not(.topics) a").first().waitFor()).then(() => page.$$eval(".areas:not(.topics) a", (a) => a.map((l) => l.getAttribute("href"))));
  for (const area of areas) {
    await page.goto(url + area);
    await page.locator(".lean summary").first().click();
    await page.locator(".lean pre").first().waitFor();
  }
  console.log(`${listed} declarations in ${areas.length} areas can be read.`);

  // The map holds everything, finds a thing by its name, and tells how two things hang together.
  await page.goto(url);
  await page.locator(".card").first().waitFor();
  await page.keyboard.press("m");
  await page.locator(".names .group").first().waitFor();
  const map = await (await fetch(`${url}data/map.json`)).json();
  await page.locator("aside .muted", { hasText: map.things.length.toLocaleString("en") }).first().waitFor();
  const inked = await page.$eval(".sky canvas", (c) => {
    const small = new OffscreenCanvas(200, 200).getContext("2d");
    small.drawImage(c, 0, 0, 200, 200);
    return small.getImageData(0, 0, 200, 200).data.filter((v, i) => i % 4 === 3 && v > 0).length;
  });
  assert(inked > 5000, `the map is drawn, ${inked} of 40000 points have ink`);
  const centre = await page.locator(".sky canvas").boundingBox();
  const names = await page.$$eval(".names span", (a) => a.map((s) => s.style.transform).join());
  await page.mouse.move(centre.x + centre.width / 2, centre.y + centre.height / 2);
  await page.mouse.wheel(0, -900);
  await page.waitForFunction((old) => [...document.querySelectorAll(".names span")].map((s) => s.style.transform).join() !== old, names);
  await page.keyboard.press("/");
  await page.keyboard.type("simple pendulum");
  await page.keyboard.press("Enter");
  await page.locator("h1", { hasText: "Simple pendulum" }).waitFor();
  assert((await page.locator(".around a").count()) > 10, "things lie around the pendulum");
  await page.getByLabel("Find the way to").fill("hydrogen atom");
  await page.getByLabel("Find the way to").press("Enter");
  await page.locator(".steps a", { hasText: "Hydrogen" }).last().waitFor();
  const way = await page.$$eval(".steps li", (a) => a.map((l) => l.innerText.replace("\n", " ")));
  assert(way.length > 2, "the way has steps between");
  console.log(`The map: ${map.things.length} things in ${map.groups.length} groups. ${way.join("; ")}.`);
  await page.locator("aside a", { hasText: "See it move" }).click();
  await page.locator("h1", { hasText: "pendulum" }).waitFor();

  // A phone in the dark, without sideways scrolling.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.emulateMedia({ colorScheme: "dark" });
  for (const id of ["", "#library", "#map", "#map/scene:hydrogen", areas[0], ...ids]) {
    await page.goto(url + id);
    await page.waitForTimeout(60);
    assert((await overflow()) <= 0, `${id || "the gallery"} scrolls sideways`);
  }
  assert.deepEqual(problems, []);
  console.log(`${ids.length} scenes pass.`);
} finally {
  await browser.close();
  // A server that stopped by itself must not hide the error above.
  if (server.exitCode === null) process.kill(-server.pid);
}
