import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Lang } from "./dates";

export type Status = "todo" | "doing" | "done";
export type Repeat = "daily" | "weekdays" | "weekly";
export type Theme = "system" | "light" | "dark";
export type Ai = "none" | "claude" | "opencode";
/** The settings saved by name. */
export type Preference = "language" | "theme" | "pin" | "day_end" | "welcomed" | "slide" | "idle_minutes" | "focus_browsers";
export type AwayAs = "break" | "meeting" | "work";

export interface Task {
  id: string;
  title: string;
  note: string;
  day: string;
  time: string | null;
  status: Status;
  sort: number;
  carried_from: string | null;
  repeat: Repeat | null;
  /** How long it should take. Without it there is no timer. */
  minutes: number | null;
  /** Seconds used, without the time since `running_since`. */
  spent: number;
  /** Seconds since 1970, while the timer runs. */
  running_since: number | null;
  /** One of the three main tasks of its day, at most. */
  main: boolean;
  /** Seconds really used, also the ones over that "5 more" took away. */
  used: number;
  /** The length before "5 more" made it longer. */
  planned: number | null;
}

export interface Suggestion {
  id: string;
  title: string;
  why: string;
  minutes: number | null;
  source: string;
}

export interface NewTask {
  title: string;
  note?: string;
  day: string;
  time: string | null;
  repeat?: Repeat | null;
  minutes?: number | null;
}

export type TaskEdit = Pick<Task, "title" | "note" | "day" | "time" | "minutes">;

export interface AppState {
  today: string;
  language: Lang | null;
  theme: Theme | null;
  on: boolean;
  knob: number;
  autostart: boolean;
  version: string;
  pin: "float" | "space";
  timer: boolean;
  day_end: string;
  ai: Ai;
  /** The floating sidebar slides away when another app is clicked. */
  slide: boolean;
  /** Browsers count as distracting during a focus session. */
  focus_browsers: boolean;
  /** True on Ubuntu for now: no recording, no keeping space and no AI connection. */
  basic?: boolean;
  /** Minutes without mouse or keyboard until the person counts as away. */
  idle_minutes: number;
}

/** The workday. Only this is recorded, and only after the person accepted. */
export interface DayState {
  tracking: "ask" | "yes" | "no";
  phase: "before" | "working" | "paused" | "ended";
  /** Seconds of work today. */
  active: number;
  paused_at: string | null;
  away: { id: number; minutes: number } | null;
  ended_by_itself: string | null;
  focus: { task: string; until: string; /** The distracting app, while the question is open. */ asking: string | null } | null;
}

export const CATEGORIES = ["coding", "design", "browsing", "communication", "meetings", "documents", "other"] as const;
export type Category = (typeof CATEGORIES)[number];

/** A coloured part of the strip, in minutes since midnight. */
export interface Piece {
  start: number;
  end: number;
  category: Category;
}

export interface AppTotal {
  /** Empty for time away that was counted as a meeting or as work. */
  app: string;
  name: string;
  seconds: number;
  distracting: boolean;
}

export interface DayLog {
  pieces: Piece[];
  totals: { category: Category; seconds: number; apps: AppTotal[] }[];
  note: string;
}

export const api = {
  state: () => invoke<AppState>("app_state"),
  list: (from: string, to: string) => invoke<Task[]>("list_tasks", { from, to }),
  add: (task: NewTask) => invoke<Task>("add_task", { task }),
  edit: (id: string, edit: TaskEdit) => invoke<Task>("edit_task", { id, edit }),
  move: (id: string, day: string) => invoke<Task>("move_task", { id, day }),
  status: (id: string, status: Status) => invoke<Task>("set_status", { id, status }),
  remove: (id: string) => invoke<void>("delete_task", { id }),
  restore: (id: string) => invoke<Task>("restore_task", { id }),
  stopRepeat: (id: string) => invoke<void>("stop_repeat", { id }),
  prefer: (key: Preference, value: string) => invoke<void>("set_preference", { key, value }),
  autostart: (on: boolean) => invoke<void>("set_autostart", { on }),
  dockOn: (on: boolean) => invoke<void>("dock_on", { on }),
  knobBusy: () => invoke<void>("knob_busy"),
  knobRest: (knob: number) => invoke<void>("knob_rest", { knob }),
  openFull: (day: string) => invoke<void>("open_full", { day }),
  minutes: (id: string, minutes: number | null) => invoke<Task>("set_minutes", { id, minutes }),
  runTimer: (id: string, run: boolean) => invoke<Task>("run_timer", { id, run }),
  moreTime: (id: string) => invoke<Task>("more_time", { id }),
  pinTimer: (on: boolean) => invoke<void>("pin_timer", { on }),
  main: (id: string, main: boolean) => invoke<Task>("set_main", { id, main }),
  place: (id: string, before: string | null, main: boolean) => invoke<Task>("place_task", { id, before, main }),
  day: () => invoke<DayState>("day_state"),
  workday: (what: "start" | "pause" | "continue" | "end") => invoke<void>("workday", { what }),
  away: (id: number, what: AwayAs) => invoke<void>("answer_away", { id, what }),
  accept: (yes: boolean) => invoke<void>("accept_tracking", { yes }),
  log: (day: string) => invoke<DayLog>("day_log", { day }),
  category: (id: string, category: string) => invoke<void>("set_category", { id, category }),
  distracting: (id: string, yes: boolean) => invoke<void>("set_distracting", { id, yes }),
  note: (day: string, note: string) => invoke<void>("set_note", { day, note }),
  /** Without a task, the running session ends. Without minutes, it lasts as long as the task. */
  focus: (id: string | null, minutes: number | null) => invoke<void>("focus", { id, minutes }),
  answerFocus: (forWork: boolean) => invoke<void>("answer_focus", { forWork }),
  forget: () => invoke<void>("forget_activity"),
  suggestions: () => invoke<Suggestion[]>("list_suggestions"),
  answer: (id: string, yes: boolean) => invoke<Task | null>("answer_suggestion", { id, yes }),
  suggestDay: () => invoke<number>("suggest_day"),
  chooseAi: (tool: Ai) => invoke<void>("choose_ai", { tool }),
  quit: () => invoke<void>("quit"),
};

/** Listens to an event from the core. Returns a function that stops listening. */
export function on<T>(event: "tasks-changed" | "settings-changed" | "show-day" | "activity-changed" | "slide-away", run: (payload: T) => void): () => void {
  let stopped = false;
  let stop: (() => void) | undefined;
  void listen<T>(event, (e) => run(e.payload)).then((off) => (stopped ? off() : (stop = off)));
  return () => {
    stopped = true;
    stop?.();
  };
}
