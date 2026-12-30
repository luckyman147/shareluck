import type { Piece, Task } from "./api";
import { minutes, ribbonRange } from "./dates";

export interface Range {
  start: number;
  end: number;
}

/** The hours the strip shows: 8 to 18, or more when something lies outside. */
export function dayRange(now: number | null, tasks: Task[], pieces: Piece[]): Range {
  const last = pieces.at(-1);
  return ribbonRange([
    ...(now === null ? [] : [now]),
    ...tasks.filter((x) => x.time && x.status !== "done").map((x) => minutes(x.time!)),
    ...(last ? [pieces[0]!.start, last.end - 1] : []),
  ]);
}

/** Where a piece lies in the range, both from 0 to 1. */
export const share = (piece: Piece, range: Range) => ({
  from: Math.max(0, (piece.start - range.start) / (range.end - range.start)),
  to: Math.min(1, (piece.end - range.start) / (range.end - range.start)),
});

/** Minutes since midnight as "HH:MM". */
export const hhmm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;

export const colour = (category: string) => `var(--${category})`;
