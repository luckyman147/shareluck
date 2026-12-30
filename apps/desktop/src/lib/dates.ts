// Days are "YYYY-MM-DD" and times "HH:MM", as in the database.
// Days are handled in UTC, so a change to summer time can never skip or repeat one.

export type Lang = "en" | "fr";

const LOCALE = { en: "en-GB", fr: "fr-FR" };
const toDate = (day: string) => new Date(`${day}T00:00:00Z`);
const toDay = (date: Date) => date.toISOString().slice(0, 10);

export function addDays(day: string, count: number): string {
  const date = toDate(day);
  date.setUTCDate(date.getUTCDate() + count);
  return toDay(date);
}

/** Moves by whole months and stays in the month: 31 January + 1 is 28 February. */
export function addMonths(day: string, count: number): string {
  const date = toDate(day);
  const wanted = date.getUTCDate();
  date.setUTCDate(1);
  date.setUTCMonth(date.getUTCMonth() + count);
  const last = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 0)).getUTCDate();
  date.setUTCDate(Math.min(wanted, last));
  return toDay(date);
}

export const mondayOf = (day: string) => addDays(day, -((toDate(day).getUTCDay() + 6) % 7));
export const isWeekend = (day: string) => [0, 6].includes(toDate(day).getUTCDay());
export const sameMonth = (a: string, b: string) => a.slice(0, 7) === b.slice(0, 7);

export function weekOf(day: string): string[] {
  const monday = mondayOf(day);
  return Array.from({ length: 7 }, (_, i) => addDays(monday, i));
}

/** Six full weeks around the month. */
export function monthGrid(day: string): string[] {
  const first = mondayOf(`${day.slice(0, 7)}-01`);
  return Array.from({ length: 42 }, (_, i) => addDays(first, i));
}

const format = (day: string, lang: Lang, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(LOCALE[lang], { ...options, timeZone: "UTC" }).format(toDate(day));

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

export const weekday = (day: string, lang: Lang) => format(day, lang, { weekday: "long" });
export const dayTitle = (day: string, lang: Lang) => capital(weekday(day, lang));
export const longDate = (day: string, lang: Lang) => format(day, lang, { day: "numeric", month: "long" });
export const shortDate = (day: string, lang: Lang) => format(day, lang, { day: "numeric", month: "short" });
export const monthTitle = (day: string, lang: Lang) => capital(format(day, lang, { month: "long", year: "numeric" }));

export const isDay = (text: string) =>
  /^\d{4}-\d{2}-\d{2}$/.test(text) && !Number.isNaN(toDate(text).getTime()) && toDay(toDate(text)) === text;

export function minutes(time: string): number {
  const [h = 0, m = 0] = time.split(":").map(Number);
  return h * 60 + m;
}

export const clock = (date: Date) =>
  `${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}`;

/** The hours a ribbon covers: 8 to 18, or more when something falls outside. In minutes. */
export function ribbonRange(marks: number[]): { start: number; end: number } {
  const start = Math.min(8 * 60, ...marks.map((m) => Math.floor(m / 60) * 60));
  const end = Math.max(18 * 60, ...marks.map((m) => Math.min(24, Math.floor(m / 60) + 1) * 60));
  return { start, end };
}
