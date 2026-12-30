// The steps of no-refresh.ps1: everything a person does in a day, as fast as they could.
import { chromium } from "playwright-core";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const browser = await chromium.connectOverCDP(`http://127.0.0.1:${process.argv[2]}`);
const find = async (name) => {
  for (let i = 0; i < 50; i++) {
    const page = browser.contexts().flatMap((c) => c.pages()).find((p) => name.test(p.url()));
    if (page) return page;
    await sleep(100);
  }
  throw new Error(`no window ${name}`);
};
const side = await find(/localhost\/(index\.html)?$/);
await side.waitForSelector("h1", { state: "attached" });
const core = (command, args) => side.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [command, args]);
const knob = () => side.evaluate(() => document.querySelector(".knob").click());

await core("set_preference", { key: "pin", value: process.argv[3] });
await core("add_task", { task: { title: "Check", day: (await core("app_state")).today, time: null, minutes: 25 } });
await core("accept_tracking", { yes: true });
await core("workday", { what: "start" });
for (let i = 0; i < 4; i++) {
  await knob();
  await sleep(700);
}
await core("pin_timer", { on: true });
await core("open_full", { day: "settings" });
await find(/full\.html/);
await sleep(1500);
await core("workday", { what: "pause" });
await core("workday", { what: "continue" });
await sleep(5000);
await core("workday", { what: "end" });
await core("pin_timer", { on: false });
core("quit").catch(() => {});
await sleep(500);
process.exit(0);
