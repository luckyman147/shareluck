import { useState, type DragEvent } from "react";
import { api, type Task } from "../lib/api";
import { inGroups, SHOWN } from "../lib/order";
import { TaskForm } from "../lib/TaskForm";
import type { Texts } from "../lib/texts";
import { TaskActions } from "./TaskActions";

interface Props {
  t: Texts;
  tasks: Task[];
  tomorrow: string;
  /** The task shown large as the next one. The first line below can be moved above it. */
  next: Task | undefined;
  /** The task just written is shown even when the list is shortened. */
  fresh: string | null;
  since: (day: string) => string;
  run: (action: Promise<unknown>) => Promise<boolean>;
  remove: (task: Task) => void;
}

const DRAG_TYPE = "application/x-team-day-task";

/** The other tasks of today: the main ones first, then the rest, and the finished ones on request. */
export function TaskList({ t, tasks, tomorrow, next, fresh, since, run, remove }: Props) {
  const [selected, setSelected] = useState<string | null>(null);
  const [form, setForm] = useState<string | null>(null);
  const [all, setAll] = useState(false);
  const [showDone, setShowDone] = useState(false);
  /** Where a dragged task would land: before a task, or at the end of a group. */
  const [over, setOver] = useState<string | null>(null);
  const { main, rest, done, hidden } = inGroups(tasks, all, fresh);
  const everyone = { main: tasks.filter((x) => x.main && x.status !== "done"), rest: tasks.filter((x) => !x.main && x.status !== "done") };

  const target = (group: "main" | "rest", before: string | null) => ({
    onDragOver: (e: DragEvent) => {
      if (!e.dataTransfer.types.includes(DRAG_TYPE)) return;
      e.preventDefault();
      e.stopPropagation();
      setOver(before ?? group);
    },
    onDrop: (e: DragEvent) => {
      e.preventDefault();
      e.stopPropagation();
      setOver(null);
      const id = e.dataTransfer.getData(DRAG_TYPE);
      if (id && id !== before) void run(api.place(id, before, group === "main"));
    },
  });

  const row = (task: Task, group: "main" | "rest" | "done") => {
    if (form === task.id)
      return (
        <li key={task.id}>
          <TaskForm t={t} day={task.day} task={task} short run={run} close={() => setForm(null)} />
        </li>
      );
    const finished = task.status === "done";
    const chosen = selected === task.id;
    const order = group === "done" ? [] : everyone[group];
    const at = order.indexOf(task);
    const above = order[at - 1] ?? (next && next.main === task.main ? next : undefined);
    const place = (before: string | null) => () => void run(api.place(task.id, before, task.main));
    return (
      <li
        key={task.id}
        className={`${finished ? "done" : ""} ${over === task.id ? "over" : ""}`}
        draggable={!finished}
        onDragStart={(e) => {
          e.dataTransfer.setData(DRAG_TYPE, task.id);
          e.dataTransfer.effectAllowed = "move";
        }}
        onDragEnd={() => setOver(null)}
        {...(group === "done" ? {} : target(group, task.id))}
      >
        <div className="row">
          <label className="check">
            <input type="checkbox" aria-label={task.title} checked={finished} onChange={() => void run(api.status(task.id, finished ? "todo" : "done"))} />
          </label>
          <button className="name" title={task.title} aria-expanded={chosen} onClick={() => setSelected(chosen ? null : task.id)}>
            <span className="title">{task.title}</span>
            {!finished && task.carried_from && <span className="soft">{t.since(since(task.carried_from))}</span>}
          </button>
          {!finished && (task.time || task.minutes) && (
            <span className="when">
              {task.time && <span className="due">{t.due(task.time)}</span>}
              {task.minutes && <span className="soft">{`${task.minutes} ${t.minWord}`}</span>}
            </span>
          )}
        </div>
        {chosen && (
          <TaskActions
            t={t}
            task={task}
            tomorrow={tomorrow}
            run={run}
            remove={remove}
            edit={() => setForm(task.id)}
            start
            up={at >= 0 && above ? place(above.id) : undefined}
            down={at >= 0 && at < order.length - 1 ? place(order[at + 2]?.id ?? null) : undefined}
          />
        )}
      </li>
    );
  };

  return (
    <div className="tasks" onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node | null) && setOver(null)}>
      {main.length > 0 && (
        <section className={over === "main" ? "over" : ""} {...target("main", null)}>
          <h3>{t.mainToday}</h3>
          <ul>{main.map((x) => row(x, "main"))}</ul>
        </section>
      )}
      {(rest.length > 0 || main.length > 0) && (
        <section className={over === "rest" ? "over" : ""} {...target("rest", null)}>
          {main.length > 0 && rest.length > 0 && <h3>{t.later}</h3>}
          <ul>{rest.map((x) => row(x, "rest"))}</ul>
        </section>
      )}
      {(hidden > 0 || all) && everyone.main.length + everyone.rest.length > SHOWN && (
        <button className="small link" onClick={() => setAll(!all)}>
          {all ? t.fewer : t.more(hidden)}
        </button>
      )}
      {done.length > 0 && (
        <>
          <button className="small link" aria-expanded={showDone} onClick={() => setShowDone(!showDone)}>
            {showDone ? t.hideDone : t.doneCount(done.length)}
          </button>
          {showDone && <ul>{done.map((x) => row(x, "done"))}</ul>}
        </>
      )}
    </div>
  );
}
