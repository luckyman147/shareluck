import { useState } from "react";
import { api, type DayState, type Task } from "../lib/api";
import { Lengths } from "../lib/Lengths";
import { TaskForm } from "../lib/TaskForm";
import type { Texts } from "../lib/texts";
import { left, seconds } from "../lib/timer";
import { useEvery } from "../lib/useData";
import { FocusLine } from "./Focus";
import { TaskActions } from "./TaskActions";

interface Props {
  t: Texts;
  task: Task;
  tomorrow: string;
  /** During a break, going back to work is the filled button. */
  quiet: boolean;
  /** A focus session needs a running workday: without one there is nothing to compare with. */
  focus: { now: DayState["focus"] } | null;
  run: (action: Promise<unknown>) => Promise<boolean>;
  remove: (task: Task) => void;
}

/** The one thing that is large: the current task, or the next one to start. */
export function Now({ t, task, tomorrow, quiet, focus, run, remove }: Props) {
  const [more, setMore] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const [editing, setEditing] = useState(false);
  const current = task.status === "doing";
  const running = task.running_since !== null;
  useEvery(running ? 5000 : 0);

  if (editing) return <TaskForm t={t} day={task.day} task={task} short run={run} close={() => setEditing(false)} />;

  const rest = current ? left(task, seconds()) : null;
  const words = rest === null ? "" : rest <= 0 ? t.timeUp : t.timeLeft(Math.ceil(rest / 60));
  return (
    <section className="current">
      <p className="soft">{current ? t.now : t.upNext}</p>
      <h2 className="title" title={task.title}>
        {task.title}
      </h2>
      {task.time && <p className="due">{t.due(task.time)}</p>}
      {!current && task.minutes && <p className="soft">{t.min(task.minutes)}</p>}
      {current && rest === null && <Lengths t={t} choose={(m) => void run(api.minutes(task.id, m))} />}
      {rest !== null && (
        <>
          <p className="left">{running ? words : t.paused(words)}</p>
          <div className="used" aria-hidden="true">
            <span style={{ width: `${Math.min(100, Math.max(0, 100 - (rest / (task.minutes! * 60)) * 100))}%` }} />
          </div>
        </>
      )}
      {focus?.now && <FocusLine t={t} task={task} focus={focus.now} run={run} close={() => {}} />}
      <div className="buttons">
        <button className={quiet ? "outlined" : "filled"} onClick={() => void run(api.status(task.id, current ? "done" : "doing"))}>
          {current ? t.finish : t.start}
        </button>
        {rest !== null && rest > 0 && <button onClick={() => void run(api.runTimer(task.id, !running))}>{running ? t.pause : t.goOn}</button>}
        {rest !== null && rest <= 0 && <button onClick={() => void run(api.moreTime(task.id))}>{t.fiveMore}</button>}
        {focus && !focus.now && (
          <button aria-expanded={choosing} onClick={() => setChoosing(!choosing)}>
            {t.focus}
          </button>
        )}
        <button aria-expanded={more} onClick={() => setMore(!more)}>
          {t.moreActions}
        </button>
      </div>
      {choosing && focus && !focus.now && <FocusLine t={t} task={task} focus={null} run={run} close={() => setChoosing(false)} />}
      {more && <TaskActions t={t} task={task} tomorrow={tomorrow} run={run} remove={remove} edit={() => setEditing(true)} />}
    </section>
  );
}
