import { useCallback, useEffect, useRef, useState } from "react";
import { api, on, type AppState, type DayLog, type DayState, type Suggestion, type Task } from "./api";
import { clock, type Lang } from "./dates";
import { chooseLanguage, errorText, TEXTS, type Texts } from "./texts";

export interface App {
  state: AppState;
  lang: Lang;
  t: Texts;
}

/** Settings and today's date, kept up to date. Also applies the language and the colours. */
export function useApp(): App | null {
  const [state, setState] = useState<AppState | null>(null);
  useEffect(() => {
    const load = () => void api.state().then(setState);
    load();
    return on("settings-changed", load);
  }, []);

  const theme = state?.theme ?? "system";
  useEffect(() => {
    const system = matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && system.matches);
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    };
    apply();
    system.addEventListener("change", apply);
    return () => system.removeEventListener("change", apply);
  }, [theme]);

  const lang = chooseLanguage(state?.language ?? null, navigator.language);
  useEffect(() => void (document.documentElement.lang = lang), [lang]);
  return state && { state, lang, t: TEXTS[lang] };
}

/** The tasks from one day to another, reloaded after each change in any window. */
export function useTasks(from: string | undefined, to: string | undefined): Task[] | null {
  const [tasks, setTasks] = useState<Task[] | null>(null);
  const latest = useRef(0);
  useEffect(() => {
    if (!from || !to) return;
    const load = () => {
      const mine = ++latest.current;
      // An older answer that arrives late must not replace a newer one.
      void api.list(from, to).then((list) => mine === latest.current && setTasks(list));
    };
    load();
    return on("tasks-changed", load);
  }, [from, to]);
  return tasks;
}

/** The workday, read again when it changes and once a minute while it runs. */
export function useDay(today: string): DayState | null {
  const [day, setDay] = useState<DayState | null>(null);
  useEffect(() => {
    let here = true;
    const load = () => void api.day().then((x) => here && setDay(x));
    load();
    const stop = on("activity-changed", load);
    return () => {
      here = false;
      stop();
    };
  }, [today]);
  return day;
}

/** Where the time of a day went. */
export function useLog(day: string): DayLog | null {
  const [log, setLog] = useState<{ day: string; log: DayLog } | null>(null);
  useEffect(() => {
    let here = true;
    const load = () => void api.log(day).then((x) => here && setLog({ day, log: x }));
    load();
    const stop = on("activity-changed", load);
    return () => {
      here = false;
      stop();
    };
  }, [day]);
  // Never the log of the day shown before.
  return log?.day === day ? log.log : null;
}

/** What an AI tool suggested for today and the person has not answered yet. */
export function useSuggestions(today: string): Suggestion[] {
  const [list, setList] = useState<Suggestion[]>([]);
  useEffect(() => {
    let here = true;
    const load = () => void api.suggestions().then((x) => here && setList(x));
    load();
    const stop = on("tasks-changed", load);
    return () => {
      here = false;
      stop();
    };
  }, [today]);
  return list;
}

/** Draws again after each period, for what depends on the time. Off when the period is 0. */
export function useEvery(ms: number) {
  const [, again] = useState(0);
  useEffect(() => {
    if (!ms) return;
    const timer = setInterval(() => again((n) => n + 1), ms);
    return () => clearInterval(timer);
  }, [ms]);
}

/** The time as "HH:MM". Changes once a minute. */
export function useClock(): string {
  const [time, setTime] = useState(() => clock(new Date()));
  useEffect(() => {
    const timer = setInterval(() => setTime(clock(new Date())), 5000);
    return () => clearInterval(timer);
  }, []);
  return time;
}

export interface Notice {
  text: string;
  undo?: () => void;
}

/** Runs actions and keeps one short message: a problem, or a chance to undo. */
export function useActions(t: Texts) {
  const [notice, setNotice] = useState<Notice | null>(null);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(null), 8000);
    return () => clearTimeout(timer);
  }, [notice]);

  const run = useCallback(
    async (action: Promise<unknown>): Promise<boolean> => {
      try {
        await action;
        setNotice(null);
        return true;
      } catch (error) {
        setNotice({ text: errorText(t, error) });
        return false;
      }
    },
    [t],
  );
  const remove = useCallback(
    async (task: Task) => {
      if (await run(api.remove(task.id))) setNotice({ text: t.removed, undo: () => void run(api.restore(task.id)) });
    },
    [run, t],
  );
  return { notice, run, remove, say: setNotice };
}
