import { api, type Task } from "../lib/api";
import type { Texts } from "../lib/texts";

interface Props {
  t: Texts;
  task: Task;
  tomorrow: string;
  run: (action: Promise<unknown>) => Promise<boolean>;
  edit: () => void;
  remove: (task: Task) => void;
  /** Left out where there is another way to start it, or nothing to move past. */
  start?: boolean;
  up?: () => void;
  down?: () => void;
}

/** What can be done with one task, in words. */
export function TaskActions({ t, task, tomorrow, run, edit, remove, start, up, down }: Props) {
  const done = task.status === "done";
  return (
    <div className="actions">
      {start && !done && (
        <button className="small strong" onClick={() => void run(api.status(task.id, "doing"))}>
          {t.start}
        </button>
      )}
      {task.status === "doing" && (
        <button className="small" onClick={() => void run(api.status(task.id, "todo"))}>
          {t.notNow}
        </button>
      )}
      {!done && (
        <button className="small" onClick={() => void run(api.main(task.id, !task.main))}>
          {task.main ? t.notMain : t.makeMain}
        </button>
      )}
      <button className="small" onClick={edit}>
        {t.edit}
      </button>
      {!done && (
        <button className="small" onClick={() => void run(api.move(task.id, tomorrow))}>
          {t.toTomorrow}
        </button>
      )}
      {up && (
        <button className="small" aria-label={t.moveUp(task.title)} onClick={up}>
          {t.up}
        </button>
      )}
      {down && (
        <button className="small" aria-label={t.moveDown(task.title)} onClick={down}>
          {t.down}
        </button>
      )}
      <button className="small" onClick={() => remove(task)}>
        {t.remove}
      </button>
    </div>
  );
}
