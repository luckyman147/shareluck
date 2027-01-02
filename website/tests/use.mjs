// Uses the built page like a visitor: npm run build && npm test
import { createServer } from "node:http";
import { existsSync, readFileSync } from "node:fs";
import { extname, join } from "node:path";
import { chromium } from "playwright-core";

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".png": "image/png" };
const server = createServer((request, response) => {
  const path = new URL(request.url, "http://x").pathname.replace(/^\/shareluck\//, "/");
  const file = join("dist", path === "/" ? "index.html" : path);
  response.statusCode = existsSync(file) ? 200 : 404;
  response.setHeader("content-type", types[extname(file)] ?? "text/plain");
  response.end(existsSync(file) ? readFileSync(file) : "");
}).listen(0);
const { windows, full, ubuntu } = Object.fromEntries([...readFileSync("src/downloads.ts", "utf8").matchAll(/(windows|full|ubuntu): (true|false)/g)].map((m) => [m[1], m[2] === "true"]));
const site = `http://localhost:${server.address().port}/shareluck/`;
const browser = await chromium.launch({ channel: "chrome", args: ["--enable-gpu"] });
let failed = 0;
const is = (name, got, wanted) => {
  const good = JSON.stringify(got) === JSON.stringify(wanted);
  if (!good) failed++;
  console.log(`${good ? "ok  " : "FAIL"} ${name}${good ? "" : `: ${JSON.stringify(got)}, not ${JSON.stringify(wanted)}`}`);
};
const open = async (options = {}, address = "", before) => {
  const context = await browser.newContext({ viewport: { width: 1440, height: 810 }, locale: "en-GB", permissions: ["clipboard-read", "clipboard-write"], ...options });
  const page = await context.newPage();
  page.problems = [];
  page.on("pageerror", (e) => page.problems.push(e.message));
  page.on("response", (r) => r.status() >= 400 && page.problems.push(r.url()));
  if (before) await page.addInitScript(before);
  await page.goto(site + address);
  return page;
};
// Counts drawn pictures, to see that nothing is drawn while nothing moves.
const count = () => {
  const draw = WebGL2RenderingContext.prototype.drawElements;
  window.draws = 0;
  WebGL2RenderingContext.prototype.drawElements = function (...a) {
    window.draws++;
    return draw.apply(this, a);
  };
};

const tests = {
  async "the round button and resting"() {
    const page = await open({}, "", count);
    const knob = page.locator("#knob");
    await knob.waitFor();
    await page.waitForTimeout(5000);
    const before = await page.evaluate(() => window.draws);
    await page.waitForTimeout(1000);
    is("nothing is drawn while nothing moves", (await page.evaluate(() => window.draws)) - before, 0);
    is("something was drawn", before > 0, true);
    const place = await knob.boundingBox();
    await knob.click();
    is("the button says what it does", await knob.getAttribute("aria-label"), "Show the sidebar");
    await page.waitForTimeout(1800);
    is("the button went to the edge", (await knob.boundingBox()).x > place.x + 60, true);
    await knob.press("Enter");
    is("the keyboard brings it back", await knob.getAttribute("aria-label"), "Hide the sidebar");
    is("no problems", page.problems, []);
  },
  async "pointing at the ribbon"() {
    const page = await open();
    await page.locator("#knob").waitFor();
    await page.evaluate(() => {
      document.documentElement.style.scrollBehavior = "auto";
      const box = document.querySelectorAll("main > section")[3].getBoundingClientRect();
      scrollTo(0, scrollY + box.top + Math.min(box.height, innerHeight) / 2 - innerHeight / 2);
    });
    await page.waitForTimeout(2500);
    is("the button is gone further down", await page.locator("#knob").isVisible(), false);
    await page.mouse.move(1010, 660);
    await page.mouse.move(1000, 655);
    is("a bar says what it is", await page.locator("#tip").textContent(), "Design, 14:05 to 15:30");
    await page.mouse.move(1000, 120);
    is("and is quiet again", await page.locator("#tip").isVisible(), false);
  },
  async "languages, links and copying"() {
    const page = await open();
    const links = await page.locator("a[data-os][href]").evaluateAll((all) => [...new Set(all.map((a) => a.href))]);
    const files = [windows && "v0.4.1/Team-Day-0.4.1-windows-small.exe", full && "v0.4.1/Team-Day-0.4.1-windows.exe", ubuntu && "v0.4.1/Team-Day-0.4.1-ubuntu.deb"].filter(Boolean);
    is("only files that exist are linked", links.map((l) => l.replace(/.*download\//, "")).sort(), files.sort());
    is("the others say so", await page.locator("a[aria-disabled]").evaluateAll((all) => [...new Set(all.map((a) => a.textContent))]), [!windows && "Windows: coming soon", !ubuntu && "Ubuntu: coming soon"].filter(Boolean));
    await page.locator("#copy").click();
    is("the command is copied", await page.evaluate(() => navigator.clipboard.readText()), "sudo apt install ./Team-Day-0.4.1-ubuntu.deb");
    await page.locator("#language").click();
    is("French", [await page.locator("h1").textContent(), await page.evaluate(() => document.documentElement.lang)], ["Une barre calme pour toute votre journée", "fr"]);
    is("every text is translated", await page.locator("[data-t]").evaluateAll((all) => all.filter((e) => !e.textContent || e.textContent === "undefined").map((e) => e.dataset.t)), []);
    await page.reload();
    is("the choice is kept", await page.evaluate(() => document.documentElement.lang), "fr");
    is("no problems", page.problems, []);
  },
  async "on Ubuntu"() {
    const page = await open({ userAgent: "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0" });
    is("Ubuntu comes first", [await page.locator(".actions a").first().textContent(), await page.locator(".systems h3").first().textContent()], [ubuntu ? "Download for Ubuntu" : "Ubuntu: coming soon", "Ubuntu, first version"]);
  },
  async "without 3D"() {
    const page = await open({}, "", () => {
      HTMLCanvasElement.prototype.getContext = () => null;
    });
    await page.locator(".flat").waitFor({ state: "attached" });
    is("pictures instead", await page.locator(".still").evaluateAll((all) => all.map((i) => i.offsetHeight > 0)), [true, true, true]);
    is("no empty button", await page.locator("#knob").isVisible(), false);
  },
  async "less motion"() {
    const page = await open({ reducedMotion: "reduce" }, "", count);
    await page.locator("#knob").waitFor();
    await page.waitForTimeout(600);
    const before = await page.evaluate(() => window.draws);
    await page.waitForTimeout(700);
    is("nothing moves by itself", (await page.evaluate(() => window.draws)) - before, 0);
  },
};
for (const width of [320, 390, 768, 1024, 2560]) {
  tests[`width ${width}`] = async () => {
    const page = await open({ viewport: { width, height: 800 }, locale: "fr-FR" });
    await page.waitForTimeout(800);
    is(`nothing is cut off at ${width}`, await page.evaluate(() => document.documentElement.scrollWidth - innerWidth <= 0), true);
    is(`no text is wider than its place at ${width}`, await page.locator("h1, h2, h3, h4, p, .button, .command").evaluateAll((all) => all.filter((e) => e.offsetWidth && e.id !== "tip" && e.getBoundingClientRect().right > innerWidth).map((e) => e.textContent.slice(0, 30))), []);
  };
}
await Promise.all(Object.entries(tests).map(([name, run]) => run().catch((e) => (failed++, console.log(`FAIL ${name}: ${e.message.slice(0, 300)}`)))));
await browser.close();
server.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
