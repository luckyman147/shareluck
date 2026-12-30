import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import * as d from "./dates";
import * as k from "./knob";
import { CATEGORIES } from "./api";
import { inGroups } from "./order";
import * as strip from "./strip";
import * as c from "./timer";
import { chooseLanguage, errorText, TEXTS } from "./texts";

describe("dates", () => {
  it("moves over month, year and summer-time borders", () => {
    expect(d.addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(d.addDays("2027-03-27", 2)).toBe("2027-03-29");
    expect(d.addDays("2028-02-28", 1)).toBe("2028-02-29");
    expect(d.addMonths("2027-01-31", 1)).toBe("2027-02-28");
    expect(d.addMonths("2026-12-15", 1)).toBe("2027-01-15");
    expect(d.addMonths("2027-01-15", -1)).toBe("2026-12-15");
  });
  it("starts weeks on Monday", () => {
    expect(d.weekOf("2026-12-29")).toEqual(["2026-12-28", "2026-12-29", "2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02", "2027-01-03"]);
    expect(d.mondayOf("2027-01-03")).toBe("2026-12-28");
    expect(d.isWeekend("2027-01-02")).toBe(true);
    expect(d.isWeekend("2027-01-01")).toBe(false);
  });
  it("covers every month with six weeks", () => {
    for (let m = "2026-01-15"; m < "2028-12-31"; m = d.addMonths(m, 1)) {
      const grid = d.monthGrid(m);
      expect(grid).toHaveLength(42);
      expect(grid).toContain(`${m.slice(0, 7)}-01`);
      expect(grid.some((x) => !d.sameMonth(x, m) && x > m)).toBe(true);
    }
  });
  it("writes dates in both languages", () => {
    expect(d.dayTitle("2026-12-29", "en")).toBe("Tuesday");
    expect(d.dayTitle("2026-12-29", "fr")).toBe("Mardi");
    expect(d.longDate("2026-12-29", "fr")).toBe("29 décembre");
    expect(d.monthTitle("2026-12-29", "fr")).toBe("Décembre 2026");
  });
  it("recognizes real days only", () => {
    expect(d.isDay("2026-12-29")).toBe(true);
    for (const bad of ["", "2026-02-30", "2026-1-5", "today"]) expect(d.isDay(bad)).toBe(false);
  });
  it("widens the ribbon only when needed", () => {
    expect(d.ribbonRange([])).toEqual({ start: 480, end: 1080 });
    expect(d.ribbonRange([600, 1079])).toEqual({ start: 480, end: 1080 });
    expect(d.ribbonRange([450, 1080])).toEqual({ start: 420, end: 1140 });
    expect(d.ribbonRange([5, 1439])).toEqual({ start: 0, end: 1440 });
  });
});

describe("round button", () => {
  it("stays on screen and is drawn to the middle", () => {
    expect(k.settle(-50, 834)).toBe(30);
    expect(k.settle(9999, 834)).toBe(804);
    expect(k.settle(417 + 27, 834)).toBe(417);
    expect(k.settle(417 + 29, 834)).toBe(446);
    expect(k.clampCentre(10, 40)).toBe(30);
  });
  it("stretches with speed up to a limit", () => {
    expect(k.stretch(0)).toBe(0);
    expect(k.stretch(-5)).toBeCloseTo(0.06);
    expect(k.stretch(500)).toBe(0.16);
  });
});

describe("timer", () => {
  const task = { minutes: 25, spent: 60, running_since: 1000 };
  it("counts only while it runs", () => {
    expect(c.left(task, 1030)).toBe(24 * 60 - 30);
    expect(c.left(task, 990)).toBe(24 * 60);
    expect(c.left({ ...task, running_since: null }, 9999)).toBe(24 * 60);
    expect(c.left({ ...task, minutes: null }, 1030)).toBeNull();
    expect(c.left(task, 1000 + 24 * 60 + 5)).toBe(-5);
  });
  it("writes the time left", () => {
    expect([0, -5, 9, 1500, 3599, 3600, 36_125].map(c.countdown)).toEqual(["00:00", "00:00", "00:09", "25:00", "59:59", "1:00:00", "10:02:05"]);
  });
  it("writes lengths of time in words", () => {
    expect([0, 59, 60, 2759, 3600, 3900, 11_400].map(c.span)).toEqual(["0 min", "0 min", "1 min", "45 min", "1 h", "1 h 05", "3 h 10"]);
  });
  it("knows when the day ends", () => {
    expect(c.dayLeft("18:00", new Date(2026, 11, 30, 17, 59, 30))).toBe(30);
    expect(c.dayLeft("18:00", new Date(2026, 11, 30, 20, 0))).toBe(0);
  });
});

describe("the day in colours", () => {
  const piece = (start: number, end: number) => ({ start, end, category: "coding" as const });
  it("covers the usual hours, and more when work lies outside", () => {
    expect(strip.dayRange(600, [], [])).toEqual({ start: 480, end: 1080 });
    expect(strip.dayRange(600, [], [piece(385, 400), piece(1100, 1200)])).toEqual({ start: 360, end: 1200 });
    expect(strip.dayRange(null, [], [piece(1430, 1440)])).toEqual({ start: 480, end: 1440 });
  });
  it("places a piece", () => {
    expect(strip.share(piece(480, 780), { start: 480, end: 1080 })).toEqual({ from: 0, to: 0.5 });
    expect(strip.hhmm(545)).toBe("09:05");
  });
});

describe("today's list", () => {
  const task = (id: string, main = false, status: "todo" | "done" = "todo") => ({ id, main, status });
  const ids = (list: { id: string }[]) => list.map((x) => x.id).join("");
  const many = [task("a", true), task("b", true), ..."cdefgh".split("").map((x) => task(x)), task("z", false, "done")];
  it("shows five open tasks, the main ones first", () => {
    const short = inGroups(many, false, null);
    expect([ids(short.main), ids(short.rest), ids(short.done), short.hidden]).toEqual(["ab", "cde", "z", 3]);
    const full = inGroups(many, true, null);
    expect([ids(full.rest), full.hidden]).toEqual(["cdefgh", 0]);
  });
  it("never hides the task just written", () => {
    const short = inGroups(many, false, "h");
    expect([ids(short.rest), short.hidden]).toEqual(["cdeh", 2]);
  });
});

describe("texts", () => {
  it("has no empty text and the same errors in both languages", () => {
    const leaves = (o: object): string[] => Object.values(o).flatMap((v) => (typeof v === "string" ? [v] : typeof v === "function" ? [v(2, "x")] : leaves(v)));
    for (const lang of ["en", "fr"] as const) for (const text of leaves(TEXTS[lang])) expect(text.trim()).not.toBe("");
    expect(Object.keys(TEXTS.fr.errors)).toEqual(Object.keys(TEXTS.en.errors));
    expect(TEXTS.en.tomorrow(1)).toBe("Tomorrow, 1 task");
  });
  it("follows the system language until one is chosen", () => {
    expect(chooseLanguage(null, "fr-TN")).toBe("fr");
    expect(chooseLanguage(null, "de")).toBe("en");
    expect(chooseLanguage("en", "fr-FR")).toBe("en");
  });
  it("never shows a technical error", () => {
    expect(errorText(TEXTS.en, "empty_title")).toBe("Write what the task is.");
    expect(errorText(TEXTS.en, "storage: disk I/O error")).toBe(TEXTS.en.problem);
  });
});

describe("colours", () => {
  const css = readFileSync("src/theme.css", "utf8");
  const read = (start: string) => {
    const block = css.slice(css.indexOf(start), css.indexOf("}", css.indexOf(start)));
    return Object.fromEntries([...block.matchAll(/--(\w+): (#[0-9a-f]{6})/g)].map((m) => [m[1], m[2]])) as Record<string, string>;
  };
  const light = (hex: string) => {
    const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const contrast = (a: string, b: string) => {
    const [x, y] = [light(a), light(b)];
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  };
  it.each([":root {", ':root[data-theme="dark"] {'])("all text in %s has a contrast of at least 4.5", (theme) => {
    const c = read(theme);
    for (const text of ["ink", "soft", "urgent"]) for (const back of ["paper", "raised"]) expect(contrast(c[text]!, c[back]!), `${text} on ${back}`).toBeGreaterThanOrEqual(4.5);
    // Pale colours are allowed on the strip: totals always carry a name. They must still be visible there.
    for (const category of CATEGORIES) for (const back of ["paper", "empty"]) expect(contrast(c[category]!, c[back]!), `${category} on ${back}`).toBeGreaterThanOrEqual(theme.includes("dark") ? 3 : 1.7);
  });
});
