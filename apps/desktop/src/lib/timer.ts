import type { Task } from "./api";
import { minutes } from "./dates";

/** The lengths offered for a new task, in minutes. */
export const LENGTHS = [15, 25, 45, 60];

export const seconds = () => Math.floor(Date.now() / 1000);

/** Seconds left for a task with a length. Negative when the time is over. */
export function left(task: Pick<Task, "minutes" | "spent" | "running_since">, now: number): number | null {
  if (task.minutes === null) return null;
  const running = task.running_since === null ? 0 : Math.max(0, now - task.running_since);
  return task.minutes * 60 - task.spent - running;
}

/** Seconds until the day ends, or 0 when it is over. */
export function dayLeft(dayEnd: string, date: Date): number {
  return Math.max(0, minutes(dayEnd) * 60 - (date.getHours() * 3600 + date.getMinutes() * 60 + date.getSeconds()));
}

/** A length of time in words: "45 min", "3 h", "3 h 10". */
export function span(total: number): string {
  const minutes = Math.floor(Math.max(0, total) / 60);
  const [h, m] = [Math.floor(minutes / 60), minutes % 60];
  return h ? (m ? `${h} h ${two(m)}` : `${h} h`) : `${m} min`;
}

const two = (n: number) => String(n).padStart(2, "0");

/** 24:05, or 1:04:05 from one hour on. */
export function countdown(total: number): string {
  const s = Math.max(0, total);
  const [h, m] = [Math.floor(s / 3600), Math.floor((s % 3600) / 60)];
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${two(m)}:${two(s % 60)}`;
}
