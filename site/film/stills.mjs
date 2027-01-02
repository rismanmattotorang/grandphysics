// Takes the pictures of the player for the README, the website and the paper.
//   cd web && npm run core && npm run data && npm run build && node ../site/film/stills.mjs
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { copyFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const web = new URL("../../web/", import.meta.url);
const { chromium } = createRequire(new URL("package.json", web))("playwright");
const at = (path) => fileURLToPath(new URL(`../../${path}`, import.meta.url));
const port = 4798;
const server = spawn("npx", ["vite", "preview", "--port", String(port), "--strictPort"], { cwd: web, stdio: "ignore", detached: true });
const url = `http://localhost:${port}/`;
const browser = await chromium.launch({ args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

/** Opens a page of the player, does something there, and keeps the picture. */
async function still(name, hash, colorScheme, [width, height], act = async () => {}) {
  const page = await browser.newPage({ viewport: { width, height }, colorScheme, deviceScaleFactor: 2 });
  page.on("pageerror", (e) => console.error(name, e.message));
  await page.goto(url + hash);
  await act(page);
  await page.screenshot({ path: at(`docs/images/${name}.jpg`), quality: 86 });
  await page.close();
  console.log(name);
}
const wait = (page, ms) => page.waitForTimeout(ms);
const SIZE = [1200, 750];
try {
  for (let i = 0; i < 50 && !(await fetch(url).catch(() => null)); i++) await new Promise((r) => setTimeout(r, 200));
  await still("player-question", "#orbit?a=0.5", "light", SIZE, async (page) => {
    await page.locator(".guess").nth(1).click();
    await page.locator(".guess.right").waitFor();
    await wait(page, 2500);
  });
  await still("player-sweep", "#orbit", "light", SIZE, async (page) => {
    await page.getByText("Every setting of a slider").click();
    await page.getByText(/Every law held in all 31 runs/).waitFor();
    await page.getByText(/Every law held in all 31 runs/).scrollIntoViewIfNeeded();
    await page.mouse.move(5, 5);
    await wait(page, 1200);
  });
  await still("player-field", "#charges", "dark", SIZE, (page) => wait(page, 2500));
  await still("player-library", `#library/${encodeURIComponent("Sᵥₙ_le_log_d")}`, "light", SIZE, (page) => page.locator(".lean h4", { hasText: "Explanation" }).waitFor().then(() => wait(page, 500)));
  await still("player-gallery", "", "light", SIZE, (page) => wait(page, 2500));
  await still("player-map", "#map", "dark", SIZE, async (page) => {
    await page.locator(".names .group").first().waitFor();
    await wait(page, 1500);
  });
  await still("player-way", "#map/scene:simple-pendulum%20to%20scene:hydrogen", "dark", SIZE, async (page) => {
    await page.locator(".steps li").nth(2).waitFor();
    await wait(page, 2500);
  });
  // The website shows the map alone, moved aside to make room for words.
  const page = await browser.newPage({ viewport: { width: 2300, height: 1080 }, colorScheme: "dark" });
  await page.goto(`${url}#map`);
  await page.locator(".names .group").first().waitFor();
  await page.addStyleTag({ content: ".key, .zooms { display: none !important; }" });
  await page.mouse.move(700, 1040);
  await page.mouse.down();
  await page.mouse.move(1040, 1050, { steps: 8 });
  await page.mouse.up();
  await wait(page, 1500);
  await page.screenshot({ path: at("site/public/media/map.jpg"), quality: 86, clip: { x: 0, y: 0, width: 1920, height: 1080 } });
  for (const [from, to] of [["question", "question"], ["sweep", "sweep"]]) copyFileSync(at(`docs/images/player-${from}.jpg`), at(`site/public/media/${to}.jpg`));
} finally {
  await browser.close();
  process.kill(-server.pid);
}
