import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { api, CATEGORIES, type AppTotal, type Task } from "../lib/api";
import { addDays, dayTitle, longDate, minutes } from "../lib/dates";
import { colour, dayRange, hhmm, share } from "../lib/strip";
import { span } from "../lib/timer";
import { useActions, useClock, useLog, useTasks, type App } from "../lib/useData";

/** One day on one page: what was done, where the time went, and what goes to tomorrow. */
export function Review({ app: { state, lang, t }, day, setDay }: { app: App; day: string; setDay: (day: string) => void }) {
  const { today } = state;
  const now = useClock();
  const log = useLog(day);
  const tasks = useTasks(day, day);
  const { notice, run } = useActions(t);
  const [open, setOpen] = useState<string | null>(null);
  const [move, setMove] = useState<string[]>([]);
  const [note, setNote] = useState<string | null>(null);
  /** What was typed and is not stored yet. */
  const unsaved = useRef<string | null>(null);
  const keep = async (text: string) => {
    await api.note(day, text);
    if (unsaved.current === text) unsaved.current = null;
  };
  useEffect(() => {
    setNote(null);
    setMove([]);
    setOpen(null);
    // Going to another day or page must not lose the note.
    return () => {
      if (unsaved.current !== null) void api.note(day, unsaved.current);
      unsaved.current = null;
    };
  }, [day]);
  useEffect(() => {
    if (note === null) return;
    const pause = setTimeout(() => unsaved.current !== null && void run(keep(note)), 600);
    return () => clearTimeout(pause);
  }, [note]);
  if (!log || !tasks) return null;

  const isToday = day === today;
  const range = dayRange(isToday ? minutes(now) : null, [], log.pieces);
  const at = (m: number) => `${((m - range.start) / (range.end - range.start)) * 100}%`;
  const hours = Array.from({ length: (range.end - range.start) / 60 - 1 }, (_, i) => range.start + (i + 1) * 60);
  const total = log.totals.reduce((sum, x) => sum + x.seconds, 0);
  const done = tasks.filter((x) => x.status === "done");
  const rest = tasks.filter((x) => x.status !== "done");
  const written = note ?? log.note;

  const save = async () => {
    const steps = async () => {
      if (unsaved.current !== null) await keep(unsaved.current);
      // A task that was finished or deleted since it was ticked stays where it is.
      for (const id of move) if (rest.some((x) => x.id === id)) await api.move(id, addDays(today, 1));
    };
    if (await run(steps())) void getCurrentWindow().close();
  };
  const used = (task: Task) =>
    task.planned === null ? "" : task.used >= 60 ? t.usedOf(span(task.used), span(task.planned * 60)) : t.plannedOnly(span(task.planned * 60));

  const program = (x: AppTotal, category: string) => {
    if (!x.app)
      return (
        <li key="away" className="line">
          <span>{t.awayFromPc}</span>
          <span>{span(x.seconds)}</span>
        </li>
      );
    const chosen = open === x.app;
    return (
      <li key={x.app}>
        <button className="line" aria-expanded={chosen} onClick={() => setOpen(chosen ? null : x.app)}>
          <span>{x.name}</span>
          <span>{span(x.seconds)}</span>
        </button>
        {chosen && (
          <div className="change">
            <label>
              {t.countsAs}
              <select value={category} disabled={!isToday} onChange={(e) => void run(api.category(x.app, e.target.value))}>
                {CATEGORIES.map((c) => (
                  <option key={c} value={c}>
                    {t.categories[c]}
                  </option>
                ))}
              </select>
            </label>
            <label>
              <input type="checkbox" checked={x.distracting} onChange={(e) => void run(api.distracting(x.app, e.target.checked))} />
              {t.distracting}
            </label>
            <p className="soft">{isToday ? t.fromToday : t.pastStays}</p>
          </div>
        )}
      </li>
    );
  };

  return (
    <div className="review">
      <header>
        <div>
          <h1>{dayTitle(day, lang)}</h1>
          <p className="soft">
            {longDate(day, lang)}
            {total > 0 && <span>{t.active(span(total))}</span>}
          </p>
        </div>
        <div className="steps">
          <button onClick={() => setDay(addDays(day, -1))}>{t.dayBefore}</button>
          {!isToday && <button onClick={() => setDay(addDays(day, 1))}>{t.dayAfter}</button>}
        </div>
      </header>

      <div className="daystrip" role="img" aria-label={t.stripOf(log.totals.map((x) => `${t.categories[x.category]} ${span(x.seconds)}`).join(", "))}>
        <div className="band">
          {log.pieces.map((x) => {
            const { from, to } = share(x, range);
            return <span key={x.start} title={t.piece(t.categories[x.category], hhmm(x.start), hhmm(x.end))} style={{ left: `${from * 100}%`, width: `${(to - from) * 100}%`, background: colour(x.category) }} />;
          })}
          {isToday && <i style={{ left: at(minutes(now)) }} />}
        </div>
        {hours.map((m) => (
          <span key={m} className="hour" style={{ left: at(m) }}>
            {m / 60}
          </span>
        ))}
      </div>

      <div className="columns">
        <section>
          <h2>{t.whereTime}</h2>
          {log.totals.length === 0 && <p className="soft">{t.nothingRecorded}</p>}
          {log.totals.map((x) => (
            <div key={x.category} className="total">
              <p className="line">
                <span>
                  <i style={{ background: colour(x.category) }} />
                  {t.categories[x.category]}
                </span>
                <span>{span(x.seconds)}</span>
              </p>
              <ul>{x.apps.filter((a, i) => i === 0 || a.seconds >= 60).map((a) => program(a, x.category))}</ul>
            </div>
          ))}
        </section>

        <section>
          <h2>{t.doneTasks(done.length)}</h2>
          <ul>
            {done.map((x) => (
              <li key={x.id} className="line">
                <span className="title">{x.title}</span>
                <span className="soft">{used(x)}</span>
              </li>
            ))}
          </ul>
          {rest.length > 0 && (
            <>
              <h2>{isToday ? t.forTomorrow : t.notDone}</h2>
              <ul>
                {rest.map((x) => (
                  <li key={x.id} className="line">
                    {isToday && !x.repeat ? (
                      <label>
                        <input type="checkbox" checked={move.includes(x.id)} onChange={(e) => setMove(e.target.checked ? [...move, x.id] : move.filter((id) => id !== x.id))} />
                        <span className="title">{x.title}</span>
                      </label>
                    ) : (
                      <span className="title">{x.title}</span>
                    )}
                    <span className="soft">{x.repeat ? t.comesBack : used(x)}</span>
                  </li>
                ))}
              </ul>
              {isToday && <p className="soft">{t.restStays}</p>}
            </>
          )}
          <h2>
            <label htmlFor="note">{t.dayNote}</label>
          </h2>
          <div className="field">
            <input id="note" value={written} maxLength={500} placeholder={t.dayNoteHint} onChange={(e) => {
                unsaved.current = e.target.value;
                setNote(e.target.value);
              }}
            />
          </div>
          <p role="status" className="problem">
            {notice?.text}
          </p>
          <button className="filled" onClick={() => void save()}>
            {t.saveClose}
          </button>
        </section>
      </div>
    </div>
  );
}
