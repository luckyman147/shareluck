import { useState, type DragEvent } from "react";
import { api, type Task } from "../lib/api";
import * as d from "../lib/dates";
import { TaskForm } from "../lib/TaskForm";
import { useActions, useClock, useTasks, type App } from "../lib/useData";

interface Props {
  app: App;
  day: string;
  setDay: (day: string) => void;
}

const DRAG_TYPE = "application/x-team-day-task";
const SHOWN_IN_MONTH = 3;

export function Schedule({ app: { state, lang, t }, day, setDay }: Props) {
  const { today } = state;
  const [month, setMonth] = useState(false);
  const days = month ? d.monthGrid(day) : d.weekOf(day);
  const tasks = useTasks(days[0], days.at(-1));
  const { notice, run, remove } = useActions(t);
  const time = useClock();
  /** The open form: a task, or a day to add one to. */
  const [form, setForm] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);

  const on = (x: string) => (tasks ?? []).filter((task) => task.day === x);
  const step = (by: number) => {
    setForm(null);
    setDay(month ? d.addMonths(day, by) : d.addDays(day, by * 7));
  };
  const isNow = month ? d.sameMonth(day, today) : days.includes(today);
  const title = month ? d.monthTitle(day, lang) : isNow ? t.thisWeek : t.weekRange(d.longDate(days[0]!, lang), d.longDate(days[6]!, lang));

  const target = (x: string) => ({
    onDragOver: (e: DragEvent) => {
      if (!e.dataTransfer.types.includes(DRAG_TYPE)) return;
      e.preventDefault();
      setOver(x);
    },
    onDragLeave: (e: DragEvent) => {
      if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(null);
    },
    onDrop: (e: DragEvent) => {
      e.preventDefault();
      setOver(null);
      const id = e.dataTransfer.getData(DRAG_TYPE);
      if (id) void run(api.move(id, x));
    },
  });
  const source = (task: Task) => ({
    draggable: true,
    onDragStart: (e: DragEvent) => {
      e.dataTransfer.setData(DRAG_TYPE, task.id);
      e.dataTransfer.effectAllowed = "move";
    },
    onDragEnd: () => setOver(null),
  });

  const item = (task: Task) => {
    const done = task.status === "done";
    if (form === task.id)
      return (
        <li key={task.id}>
          <TaskForm t={t} day={task.day} task={task} run={run} close={() => setForm(null)} />
          <button onClick={async () => (setForm(null), await remove(task))}>{t.remove}</button>
        </li>
      );
    return (
      <li key={task.id} className={`task ${done ? "done" : ""}`} {...source(task)}>
        <label className="check">
          <input type="checkbox" aria-label={task.title} checked={done} onChange={() => void run(api.status(task.id, done ? "todo" : "done"))} />
        </label>
        <button className="name" onClick={() => setForm(task.id)}>
          <span className="title">{task.title}</span>
          {task.status === "doing" && <span className="soft">{t.now}</span>}
          {task.note && <span className="soft note">{task.note}</span>}
        </button>
        {!done && task.time && <span className="due">{task.time}</span>}
      </li>
    );
  };

  const column = (x: string) => {
    const list = on(x);
    const isToday = x === today;
    const marks = list.filter((task) => task.time && task.status !== "done").map((task) => d.minutes(task.time!));
    const now = d.minutes(time);
    const range = d.ribbonRange(isToday ? [...marks, now] : marks);
    const at = (m: number) => `${((m - range.start) / (range.end - range.start)) * 100}%`;
    return (
      <section key={x} aria-label={d.dayTitle(x, lang)} className={`day ${isToday ? "today" : ""} ${over === x ? "over" : ""}`} {...target(x)}>
        <header>
          <h2>{d.dayTitle(x, lang)}</h2>
          <span className="soft">{isToday ? t.today : d.shortDate(x, lang)}</span>
        </header>
        <div className="flat" aria-hidden="true">
          {marks.map((m, i) => (
            <div key={i} className="mark" style={{ left: at(m) }} />
          ))}
          {isToday && <div className="now" style={{ left: at(now) }} />}
        </div>
        {list.length > 0 && <ul>{list.map(item)}</ul>}
        {tasks && list.length === 0 && form !== x && <p className="nothing">{t.nothing}</p>}
        {form === x ? (
          <TaskForm t={t} day={x} run={run} close={() => setForm(null)} />
        ) : (
          <button className="strong" aria-label={`${t.add}, ${d.dayTitle(x, lang)}`} onClick={() => setForm(x)}>
            {t.add}
          </button>
        )}
      </section>
    );
  };

  const cell = (x: string) => {
    const list = on(x);
    return (
      <div key={x} className={`cell ${x === today ? "today" : ""} ${d.sameMonth(x, day) ? "" : "outside"} ${over === x ? "over" : ""}`} {...target(x)}>
        <button className="date" aria-label={`${d.dayTitle(x, lang)} ${d.longDate(x, lang)}`} onClick={() => (setMonth(false), setDay(x))}>
          {Number(x.slice(8))}
        </button>
        <ul>
          {list.slice(0, SHOWN_IN_MONTH).map((task) => (
            <li key={task.id} className={task.status === "done" ? "done" : ""} title={task.title} {...source(task)}>
              <span className="title">{task.title}</span>
            </li>
          ))}
        </ul>
        {list.length > SHOWN_IN_MONTH && <span className="soft">{t.more(list.length - SHOWN_IN_MONTH)}</span>}
      </div>
    );
  };

  // The weekend appears when it holds something, is today, or was asked for.
  const shown = days.filter((x) => !d.isWeekend(x) || x === today || x === day || on(x).length > 0);

  return (
    <>
      <div className="head">
        <h1>{title}</h1>
        <div className="moves">
          {!isNow && (
            <button className="strong" onClick={() => setDay(today)}>
              {t.today}
            </button>
          )}
          <button className="strong" onClick={() => step(-1)}>
            {t.previous}
          </button>
          <button className="strong" onClick={() => step(1)}>
            {t.next}
          </button>
          <button className="strong" onClick={() => (setForm(null), setMonth(!month))}>
            {month ? t.showWeek : t.showMonth}
          </button>
        </div>
      </div>
      <div className="notice" role="status">
        {notice && <p className="problem">{notice.text}</p>}
        {notice?.undo && (
          <button className="strong link" onClick={notice.undo}>
            {t.undo}
          </button>
        )}
      </div>
      {month ? (
        <div className="month">
          {days.slice(0, 7).map((x) => (
            <span key={x} className="soft weekday">
              {d.dayTitle(x, lang)}
            </span>
          ))}
          {days.map(cell)}
        </div>
      ) : (
        <div className="week">{shown.map(column)}</div>
      )}
    </>
  );
}
