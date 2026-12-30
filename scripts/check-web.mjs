// Opens the built page (or --url) in headless Chromium and saves pictures of three visits. In the
// first it sets a skirmish up, plays, leaves, loads the page again and goes on; a save of an older
// version is refused. In the second it trains farmers and a scout, sees the scout explore, places a shelter, selects people and sends
// them somewhere with the mouse. In the third it leads another people and builds what only that has.
//
//   scripts/build-web.sh && node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2] [--visit skirmish|people|tribe]
//
// `--visit` makes only one of the visits: CI makes them side by side.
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
  console.error("usage: node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2] [--visit skirmish|people|tribe]");
  process.exit(2);
}
const visit = option("--visit");
if (rest.includes("--visit") && !["skirmish", "people", "tribe"].includes(visit)) throw new Error(`no visit ${visit}`);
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
  // Buttons by the name they have in crates/dustline-client/src/hud.rs.
  const press = async (name) => {
    const at = (await until(name, (s) => s.buttons[name])).buttons[name];
    await page.mouse.click(...at, { delay: 30 });
  };
  const same = (what, a, b) => {
    if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: ${JSON.stringify([a, b])}`);
  };

  if (!visit || visit === "skirmish") {
    await page.goto(url);
    await until("the setup screen", (s) => s.menu === "nothing");
    await until("the kit's models", (s) => s.models === "kit");
    await press("Land(Large)");
    await until("the large land", (s) => s.setup.land === "Large");
    await press("MoreRivals");
    await until("a third enemy", (s) => s.setup.rivals.length === 3);
    await press("Skill(0, Hard)");
    await until("a hard one", (s) => s.setup.rivals[0].skill === "Hard");
    await press("Lead(Kestrels)");
    await until("another people", (s) => s.setup.clan === "Kestrels");
    await press("Against(1)");
    await until("a chosen enemy", (s) => s.setup.rivals[1].clan);
    await press("Fog(Mapped)");
    await until("the known land", (s) => s.setup.fog === "Mapped");
    await press("Fog(Unknown)");
    await until("the unknown land", (s) => s.setup.fog === "Unknown");
    await picture("setup");
    const { setup } = await state();
    await press("Begin");
    await until("the match", (s) => s.menu === null && s.help);
    await press("Help");
    await press("Speed(4)");
    const played = await until("some of the match", (s) => s.ticks > 60);
    same("the setup", played.setup, setup);
    same("tribes", played.them.length, 3);
    if (played.explored > 0.2 || played.found) throw new Error(`the start shows ${played.explored} of the land`);
    await picture("skirmish");
    await press("Help");
    await press("ToMenu");
    await until("the setup screen again", (s) => s.menu === "match");
    await page.reload();
    const back = await until("the match that was left", (s) => s.menu === "match");
    if (back.ticks >= 60) throw new Error("the page did not load again");
    await picture("continue");
    await press("Continue");
    const again = await until("the match goes on", (s) => s.menu === null);
    same("the setup", again.setup, setup);
    if (again.ticks < played.ticks) throw new Error(`${again.ticks} ticks after ${played.ticks}`);
    // It waits for the player to look around.
    if (!again.paused) throw new Error("it does not wait");
    await page.keyboard.press("Space");
    await until("time passes", (s) => s.ticks > again.ticks + 5);
    console.log(`left after more than ${played.ticks} ticks, went on at ${again.ticks}`);
    const size = await page.evaluate(() => {
      const text = localStorage.getItem("dustline.match");
      const older = text.replace(/"version":\d+/, '"version":1');
      // The page saves the match when it is left, so the older save is put there after that.
      addEventListener("pagehide", () => localStorage.setItem("dustline.match", older));
      return text.length;
    });
    console.log(`the save has ${size} characters`);
    await page.reload();
    await until("the old save is refused", (s) => s.menu === "refused");
    await picture("refused");
  }

  if (!visit || visit === "people") {
    const start = Date.now();
    await page.goto(`${url}&seed=5`);
    const loaded = await until("the first frame", (s) => s.help === true);
    console.log(`loaded in ${Date.now() - start} ms on ${loaded.renderer}`);
    await picture("loaded");
    await press("Help");
    await until("the match", (s) => !s.help && s.ticks > 5);
    const teach = async (trade) => {
      const { buttons } = await until("who could learn it", (s) => Object.keys(s.buttons).some((b) => b.startsWith("Teach(")));
      // The most suited stands at the top.
      const all = Object.entries(buttons).filter(([name]) => name.startsWith("Teach(") && name.endsWith(`${trade})`));
      await press(all.sort((a, b) => a[1][1] - b[1][1])[0][0]);
    };
    await press("Choose(Trade(Farmer))");
    await teach("Farmer");
    await until("a farmer in training", (s) => s.us.learning === 1);
    await picture("choose");
    await teach("Farmer");
    await until("two farmers in training", (s) => s.us.learning === 2);
    await press("Choose(Trade(Farmer))");
    await until("the list is closed", (s) => !Object.keys(s.buttons).some((b) => b.startsWith("Teach(")));

    await press("Choose(Trade(Scout))");
    await teach("Scout");
    await until("a scout in training", (s) => s.us.learning === 3);
    await press("Choose(Trade(Scout))");

    // The truck stands below the camp.
    await page.mouse.click(528, 490, { delay: 30 });
    await until("the truck", (s) => s.selected === 1);
    await picture("truck");
    const { buttons } = await until("a site to haul from", (s) => Object.keys(s.buttons).some((b) => b.startsWith("Haul(")));
    await press(Object.keys(buttons).find((name) => name.startsWith("Haul(")));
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
    // Whoever is in training was among them and has to go back to the camp.
    await press("Release");
    await press("Speed(4)");
    const clock = Date.now();
    await page.waitForTimeout(20_000);
    const now = await state();
    if (now.ticks <= picked.ticks) throw new Error("the match stands still");
    console.log(`${now.ticks - picked.ticks} ticks in ${Date.now() - clock} ms`);
    await press("People");
    await page.waitForTimeout(3000);
    await picture("people");
    await press("People");
    const known = (await state()).explored;
    const scouting = await until("the scout finds new land", (s) => s.scouts === 1 && s.explored > known + 0.03, 420);
    console.log(`a scout brought the known land from ${known.toFixed(2)} to ${scouting.explored.toFixed(2)}`);
    await picture("scout");
    delete now.buttons;
    console.log(JSON.stringify(now));
  }

  if (!visit || visit === "tribe") {
    await page.goto(url);
    await until("the setup screen", (s) => s.menu);
    await press("Lead(Thornwell)");
    await until("Thornwell", (s) => s.setup.clan === "Thornwell");
    await page.waitForTimeout(4000);
    await picture("tribes");
    await press("Begin");
    await until("their match", (s) => s.menu === null && s.help);
    await press("Help");
    const first = (await until("their camp", (s) => !s.help && s.us)).us;
    same("the people led", first.clan, "Thornwell");
    await press("Build(DeepWell)");
    await until("the well at the pointer", (s) => s.placing);
    for (const at of [[620, 330], [700, 200], [420, 330], [560, 130], [360, 220]]) {
      await page.mouse.click(...at, { delay: 30 });
      await page.waitForTimeout(3000);
      if (!(await state()).placing) break;
    }
    await until("the well's site", (s) => s.us.buildings === first.buildings + 1);
    await press("Speed(4)");
    await until("the well draws water", (s) => s.us.own === 1, 900);
    await picture("well");
  }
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
