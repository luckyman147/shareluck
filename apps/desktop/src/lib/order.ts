import type { Task } from "./api";

/** Open tasks shown before "3 more". */
export const SHOWN = 5;

/** Splits today's tasks for the sidebar. Main tasks and the one just written are always shown. */
export function inGroups<T extends Pick<Task, "id" | "status" | "main">>(tasks: T[], all: boolean, fresh: string | null) {
  const open = tasks.filter((x) => x.status !== "done");
  const main = open.filter((x) => x.main);
  const others = open.filter((x) => !x.main);
  const room = Math.max(0, SHOWN - main.length);
  const rest = all ? others : others.filter((x, i) => i < room || x.id === fresh);
  return { main, rest, done: tasks.filter((x) => x.status === "done"), hidden: others.length - rest.length };
}
