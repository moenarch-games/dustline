// Opens the built page (or --url) in headless Chromium, trains farmers, places a
// shelter, selects people and sends them somewhere with the mouse, then saves pictures.
//
//   scripts/build-web.sh && node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2]
//
// Needs Playwright: `npm install --no-save playwright`, or its path in PLAYWRIGHT. Chromium draws
// with its software renderer, a second or more a frame: this takes some minutes and shows that the
// page loads, draws and plays, not how fast.
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import path from "node:path";

const { chromium } = await import(process.env.PLAYWRIGHT ?? "playwright");
const [out, ...rest] = process.argv.slice(2);
const option = (name) => (rest.includes(name) ? rest[rest.indexOf(name) + 1] : undefined);
if (!out) {
  console.error("usage: node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2]");
  process.exit(2);
}
await mkdir(out, { recursive: true });

const root = path.resolve(import.meta.dirname, "../web/dist");
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const server = createServer(async (request, response) => {
  const name = new URL(request.url, "http://localhost").pathname;
  const file = path.join(root, name === "/" ? "index.html" : name);
  const body = file.startsWith(root + path.sep) && (await readFile(file).catch(() => null));
  if (!body) return response.writeHead(404).end();
  response.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" });
  response.end(body);
});
let url = option("--url");
if (!url) {
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  url = `http://127.0.0.1:${server.address().port}/`;
}
const renderer = option("--renderer") ?? "webgl2";
if (renderer) url += `?renderer=${renderer}`;

const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
const problems = [];
page.on("console", (m) => {
  console.log(`[${m.type()}] ${m.text()}`);
  if (m.type() === "error") problems.push(m.text());
});
page.on("pageerror", (error) => {
  if (!String(error).includes("Using exceptions for control flow")) problems.push(String(error));
});
page.on("requestfailed", (request) => problems.push(`failed: ${request.url()}`));
page.on("response", (r) => r.status() >= 400 && problems.push(`${r.status()}: ${r.url()}`));

const state = () => page.evaluate(() => JSON.parse(window.dustline ?? "null"));
const until = async (what, test, seconds = 120) => {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const now = await state().catch(() => null);
    if (now && test(now)) return now;
    const failed = await page.locator("body[data-failed] #note").textContent({ timeout: 100 }).catch(() => null);
    if (failed) throw new Error(failed);
    if (Date.now() > end) throw new Error(`timed out: ${what}; ${JSON.stringify(now)}`);
    await page.waitForTimeout(250);
  }
};
const picture = (name) => page.screenshot({ path: path.join(out, `${name}.png`), timeout: 120_000 });

try {
  const start = Date.now();
  await page.goto(`${url}&seed=5`);
  const loaded = await until("the first frame", (s) => s.help === true);
  console.log(`loaded in ${Date.now() - start} ms on ${loaded.renderer}`);
  await picture("loaded");
  // Buttons by the name they have in crates/dustline-client/src/hud.rs.
  const press = async (name) => {
    const at = (await until(name, (s) => s.buttons[name])).buttons[name];
    await page.mouse.click(...at, { delay: 30 });
  };
  await press("Help");
  await until("the match", (s) => !s.help && s.ticks > 5);
  await press("TrainOne(Farmer)");
  await until("a farmer in training", (s) => s.us.learning === 1);
  await press("TrainOne(Farmer)");
  await until("two farmers in training", (s) => s.us.learning === 2);

  // The truck stands below the camp.
  await page.mouse.click(528, 490, { delay: 30 });
  await until("the truck", (s) => s.selected === 1);
  await picture("truck");
  await press("Haul");
  await until("the route", (s) => s.hauling === 1);
  await press("Found");
  await until("the new camp at the pointer", (s) => s.asking);
  await page.keyboard.press("Escape");
  await until("no camp", (s) => !s.asking);

  const { us } = await state();
  await press("Build(Shelter)");
  await until("the shelter at the pointer", (s) => s.placing);
  for (const at of [[620, 330], [700, 200], [420, 330], [560, 130]]) {
    await page.mouse.click(...at, { delay: 30 });
    await page.waitForTimeout(3000);
    if (!(await state()).placing) break;
  }
  await until("the shelter's site", (s) => s.us.buildings === us.buildings + 1);

  await page.mouse.move(230, 80);
  await page.mouse.down();
  await page.mouse.move(700, 340, { steps: 4 });
  await page.waitForTimeout(1500);
  await page.mouse.up();
  const picked = await until("a selection", (s) => s.selected > 0);
  await page.mouse.click(600, 120, { button: "right", delay: 30 });
  await until("the order", (s) => s.ordered > 0);
  await picture("orders");
  await press("Speed(4)");
  const clock = Date.now();
  await page.waitForTimeout(20_000);
  const now = await state();
  if (now.ticks <= picked.ticks) throw new Error("the match stands still");
  console.log(`${now.ticks - picked.ticks} ticks in ${Date.now() - clock} ms`);
  await press("People");
  await page.waitForTimeout(3000);
  await picture("people");
  delete now.buttons;
  console.log(JSON.stringify(now));
} catch (error) {
  problems.push(String(error));
  await picture("failed").catch(() => {});
} finally {
  await browser.close();
  server.close();
}
if (problems.length) {
  console.error("problems:\n" + problems.join("\n"));
  process.exit(1);
}
console.log("ok");
