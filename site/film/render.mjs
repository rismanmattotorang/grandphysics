// Renders shots of the film. Each shot is a function of time, so every run gives the same pictures.
//   cd web && npm run build && node ../site/film/render.mjs OUT [shot...]
// The shots of the IDE need screen recordings, OUT/ide.mp4 and OUT/ask.mp4, which record.sh makes. ffmpeg joins the shots with the sound of score.py.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const web = new URL("../../web/", import.meta.url);
const need = createRequire(new URL("package.json", web));
const { createServer } = await import(need.resolve("vite").replace("index.cjs", "index.js"));
const { chromium } = createRequire(import.meta.url)("playwright");
const FPS = 30;
const [out, ...only] = process.argv.slice(2);
const root = fileURLToPath(new URL("../../", import.meta.url));
const server = await createServer({ root, configFile: false, logLevel: "error", appType: "mpa", server: { port: 0, watch: null, hmr: false }, resolve: { alias: { "@fontsource": `${root}web/node_modules/@fontsource` } }, cacheDir: `${out}/.vite-${only.join("-")}` });
await server.listen();
const base = server.resolvedUrls.local[0];

// The player takes its time from the film and not from the clock on the wall.
function clock() {
  let now = 0;
  let last = 0;
  let queue = new Map();
  window.requestAnimationFrame = (f) => (queue.set(++last, f), last);
  window.cancelAnimationFrame = (id) => void queue.delete(id);
  performance.now = () => now;
  window.advance = (ms) => {
    now += ms;
    const due = queue;
    queue = new Map();
    for (const f of due.values()) f(now);
  };
}

/** What the hand does in the player: between two times it moves to an element, clicks it, and then a column scrolls. */
const HANDS = {
  predict: { page: "#orbit?a=0.5", moves: [[3.6, 5.2, ".guess >> nth=1", "click"]], scroll: ["aside", 260] },
  sweep: { page: "#orbit", moves: [[0.6, 1.6, "text=Every setting of a slider", "click"]], scroll: ["main", 250] },
  map: { page: "#map", moves: [[4.8, 6.2, "text=The way from a pendulum", "click"]], scroll: ["aside", 0] },
};

const browser = await chromium.launch({ args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
// The order of join.sh.
const ALL = ["open", "title", "predict", "sweep", "ide", "ask", "map", "agents", "scenes", "end"];
const names = only.length ? only : ALL;

/** The words of the film as captions, each at its time in the whole film. */
function captions(shots) {
  const stamp = (t) => new Date(t * 1000).toISOString().slice(11, 23);
  let before = 0;
  let text = "WEBVTT\n";
  for (const name of ALL) {
    for (const [from, to, words, , sub] of shots[name].words) text += `\n${stamp(before + from)} --> ${stamp(before + to)}\n${[words, sub].filter(Boolean).join("\n")}\n`;
    before += shots[name].length;
  }
  return text;
}
for (const name of names) {
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, colorScheme: "dark" });
  page.on("pageerror", (e) => console.error(name, e.message));
  const hand = HANDS[name];
  if (hand) await page.addInitScript(clock);
  await page.goto(`${base}site/film/film.html`);
  await page.waitForFunction(() => window.film, null, { polling: 100 });
  await page.evaluate(() => document.fonts.ready);
  const length = await page.evaluate((n) => window.film.SHOTS[n].length, name);
  writeFileSync(`${out}/film.vtt`, captions(await page.evaluate(() => window.film.SHOTS)));
  const encoder = spawn("ffmpeg", ["-y", "-loglevel", "error", "-f", "image2pipe", "-framerate", String(FPS), "-c:v", "mjpeg", "-i", "-", "-c:v", "libx264", "-crf", "14", "-preset", "veryfast", "-pix_fmt", "yuv420p", `${out}/${name}-shot.mp4`], { stdio: ["pipe", "inherit", "inherit"] });
  let player;
  let stills = [];
  if (hand) {
    await page.evaluate((src) => Object.assign(document.getElementById("player"), { hidden: false, src }), `/web/dist/index.html${hand.page}`);
    player = page.frames().find((f) => f !== page.mainFrame()) ?? (await page.waitForEvent("frameattached"));
    await player.locator(name === "map" ? ".steps a" : ".stage").first().waitFor();
  }
  if (["ide", "ask"].includes(name)) {
    mkdirSync(`${out}/${name}`, { recursive: true });
    await new Promise((done) => spawn("ffmpeg", ["-y", "-loglevel", "error", "-i", `${out}/${name}.mp4`, "-q:v", "2", `${out}/${name}/%04d.jpg`]).on("exit", done));
    stills = readdirSync(`${out}/${name}`).sort();
    await page.evaluate(() => (document.getElementById("shot").hidden = false));
  }
  let at = [1500, 900];
  let start = at;
  for (let i = 0; i < Math.round(length * FPS); i++) {
    const t = i / FPS;
    await page.evaluate(([n, t]) => window.film.seek(n, t), [name, t]);
    for (const [from, to, target, act] of hand?.moves ?? []) {
      if (t < from || t > to + 0.6) continue;
      // The click may take the element away.
      const box = t <= to && (await player.locator(target).first().boundingBox());
      if (i === Math.ceil(from * FPS)) start = at;
      const k = Math.min(1, (t - from) / (to - from));
      const s = k * k * (3 - 2 * k);
      // boundingBox already counts the scale of the frame.
      if (box) at = [start[0] + (box.x + box.width * 0.6 - start[0]) * s, start[1] + (box.y + box.height / 2 - start[1]) * s];
      const down = i === Math.round(to * FPS);
      await page.evaluate(([x, y, show]) => Object.assign(document.getElementById("cursor"), { hidden: !show }).setAttribute("style", `left:${x}px;top:${y}px`), [...at, t < to + 0.55]);
      if (down && act === "click") await player.locator(target).first().evaluate((e) => e.click());
    }
    if (player) {
      const after = Math.min(1, Math.max(0, (t - hand.moves[0][1] - 0.5) / 1.2));
      await player.evaluate(([column, by]) => document.querySelector(column).scrollTo(0, by), [hand.scroll[0], hand.scroll[1] * after * after * (3 - 2 * after)]);
      await player.evaluate((ms) => window.advance(ms), 1000 / FPS);
      await page.waitForTimeout(8);
    }
    if (stills.length) await page.evaluate((src) => { const shot = document.getElementById("shot"); shot.src = src; return shot.decode(); }, `data:image/jpeg;base64,${readFileSync(`${out}/${name}/${stills[Math.min(i, stills.length - 1)]}`, "base64")}`);
    const jpeg = await page.screenshot({ type: "jpeg", quality: 95 });
    if (!encoder.stdin.write(jpeg)) await new Promise((r) => encoder.stdin.once("drain", r));
  }
  encoder.stdin.end();
  await new Promise((done) => encoder.on("exit", done));
  await page.close();
  console.log(name, length);
}
await browser.close();
await server.close();
