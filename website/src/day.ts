/** The sample day on this page. Times are minutes since midnight. */
export type Kind = "coding" | "design" | "browsing" | "meetings" | "communication" | "documents";

export interface Piece {
  from: number;
  to: number;
  kind: Kind;
}

export const START = 9 * 60;
export const END = 17 * 60 + 30;
/** The time shown in the picture of the sidebar. */
export const NOW = 14 * 60 + 20;

/** The same colours as in the app. */
export const COLOURS: Record<Kind, string> = {
  coding: "#2F5D57",
  design: "#C99A35",
  browsing: "#93AFBF",
  meetings: "#4A5A8C",
  communication: "#A8674F",
  documents: "#7A7F4B",
};

export const DAY: Piece[] = [
  { from: 542, to: 630, kind: "coding" },
  { from: 630, to: 645, kind: "browsing" },
  { from: 645, to: 700, kind: "coding" },
  // Away from 11:40 for 18 minutes.
  { from: 718, to: 745, kind: "communication" },
  // Lunch until 13:20.
  { from: 800, to: 845, kind: "meetings" },
  { from: 845, to: 930, kind: "design" },
  { from: 930, to: 945, kind: "browsing" },
  { from: 945, to: 980, kind: "documents" },
  { from: 980, to: 1035, kind: "coding" },
];

export const clock = (minutes: number) => `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
