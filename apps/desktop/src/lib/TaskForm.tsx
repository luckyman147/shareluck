import { useState, type FormEvent, type KeyboardEvent } from "react";
import { api, type Repeat, type Task } from "./api";
import type { Texts } from "./texts";

interface Props {
  t: Texts;
  day: string;
  /** Left out when adding a new task. */
  task?: Task;
  /** The sidebar asks only for the title, the time and the length. */
  short?: boolean;
  run: (action: Promise<unknown>) => Promise<boolean>;
  close: () => void;
}

export function TaskForm({ t, day: firstDay, task, short, run, close }: Props) {
  const [title, setTitle] = useState(task?.title ?? "");
  const [time, setTime] = useState(task?.time ?? "");
  const [day, setDay] = useState(task?.day ?? firstDay);
  const [note, setNote] = useState(task?.note ?? "");
  const [length, setLength] = useState(task?.minutes?.toString() ?? "");
  const [repeat, setRepeat] = useState<Repeat | "none">("none");

  const save = async (event: FormEvent) => {
    event.preventDefault();
    const minutes = length === "" ? null : Number(length);
    if (minutes !== null && !Number.isInteger(minutes)) return void run(Promise.reject("bad_minutes"));
    if (task) {
      if (await run(api.edit(task.id, { title, note, day, time: time || null, minutes }))) close();
      return;
    }
    if (await run(api.add({ title, note, day, time: time || null, repeat: repeat === "none" ? null : repeat, minutes }))) close();
  };
  const keys = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    close();
  };

  return (
    <form className="form" onSubmit={save} onKeyDown={keys} noValidate>
      <label className="field">
        {t.title}
        <input autoFocus value={title} maxLength={200} onChange={(e) => setTitle(e.target.value)} />
      </label>
      {!short && (
        <label className="field">
          {t.day}
          <input type="date" value={day} onChange={(e) => setDay(e.target.value)} />
        </label>
      )}
      <label className="field">
        {t.time}
        <input type="time" value={time} onChange={(e) => setTime(e.target.value)} />
      </label>
      <label className="field">
        {t.length}
        <input type="number" min={1} max={600} value={length} onChange={(e) => setLength(e.target.value)} />
      </label>
      {!short && !task && (
        <label className="field">
          {t.repeat}
          <select value={repeat} onChange={(e) => setRepeat(e.target.value as Repeat | "none")}>
            {(["none", "daily", "weekdays", "weekly"] as const).map((r) => (
              <option key={r} value={r}>
                {t.repeats[r]}
              </option>
            ))}
          </select>
        </label>
      )}
      {!short && (
        <label className="field">
          {t.note}
          <textarea rows={2} value={note} onChange={(e) => setNote(e.target.value)} />
        </label>
      )}
      {task?.repeat && (
        <p className="soft">
          {t.repeatsNote[task.repeat]} {t.thisDayOnly}
        </p>
      )}
      <div className="buttons">
        <button type="submit" className="outlined">
          {task ? t.save : t.addShort}
        </button>
        <button type="button" onClick={close}>
          {t.cancel}
        </button>
        {task?.repeat && !short && (
          <button type="button" onClick={async () => (await run(api.stopRepeat(task.id))) && close()}>
            {t.stopRepeat}
          </button>
        )}
      </div>
    </form>
  );
}
