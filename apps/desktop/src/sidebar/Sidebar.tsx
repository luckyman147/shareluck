import { useEffect, useRef, useState, type FormEvent } from "react";
import { api, on } from "../lib/api";
import { addDays, dayTitle, longDate, minutes, weekday } from "../lib/dates";
import { SLIDE_MS } from "../lib/knob";
import { Lengths } from "../lib/Lengths";
import { dayRange } from "../lib/strip";
import { span } from "../lib/timer";
import { useActions, useClock, useDay, useLog, useSuggestions, useTasks, type App } from "../lib/useData";
import { BackToWork } from "./Focus";
import { Knob } from "./Knob";
import { Now } from "./Now";
import { Ribbon } from "./Ribbon";
import { StartDay } from "./StartDay";
import { TaskList } from "./TaskList";
import { WelcomeBack } from "./WelcomeBack";

export function Sidebar({ app: { state, lang, t } }: { app: App }) {
  const { today } = state;
  const tomorrow = addDays(today, 1);
  const all = useTasks(today, tomorrow);
  const day = useDay(today);
  const pieces = useLog(today)?.pieces ?? [];
  const time = useClock();
  const { notice, run, remove, say } = useActions(t);
  const [open, setOpen] = useState(state.on);
  const [title, setTitle] = useState("");
  /** The task just written: a timer can be set right away. */
  const [fresh, setFresh] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  /** The day on which the person did not want to choose main tasks first. */
  const [skipped, setSkipped] = useState<string | null>(null);
  const ideas = useSuggestions(today);
  const hideTimer = useRef(0);
  useEffect(() => () => clearTimeout(hideTimer.current), []);

  const toggle = () => {
    clearTimeout(hideTimer.current);
    setOpen(!open);
    // The space is given back only after the sidebar has slid out.
    if (open) hideTimer.current = window.setTimeout(() => void api.dockOn(false), SLIDE_MS);
    else void api.dockOn(true);
  };
  const slide = useRef(toggle);
  useEffect(() => {
    slide.current = open ? toggle : () => {};
  });
  useEffect(() => on("slide-away", () => slide.current()), []);

  const tasks = (all ?? []).filter((x) => x.day === today);
  const current = tasks.find((x) => x.status === "doing");
  const todo = tasks.filter((x) => x.status === "todo");
  const planned = (all ?? []).filter((x) => x.day === tomorrow && x.status !== "done").length;
  const range = dayRange(minutes(time), tasks, pieces);

  const working = day?.phase === "working";
  const outside = day !== null && day.tracking !== "no" && (day.phase === "before" || day.phase === "ended");
  const choosing = outside && day.phase === "before" && !current && todo.length > 0 && skipped !== today;
  const large = current ?? (day && !choosing && day.phase !== "ended" ? todo[0] : undefined);
  const list = tasks.filter((x) => x !== large);

  const workday = (what: "start" | "pause" | "continue" | "end") => void run(api.workday(what));
  // The first time, a page explains what is recorded.
  const start = () => (day?.tracking === "yes" ? workday("start") : void api.openFull("consent"));

  const end = async () => {
    if (await run(api.workday("end"))) void api.openFull("review");
  };

  const quickAdd = async (event: FormEvent) => {
    event.preventDefault();
    await run(
      api.add({ title, day: today, time: null }).then((task) => {
        setTitle("");
        setFresh(task.id);
      }),
    );
  };
  const suggest = async () => {
    setAsking(true);
    let count = 0;
    if ((await run(api.suggestDay().then((n) => (count = n)))) && count === 0) say({ text: t.noIdeas });
    setAsking(false);
  };
  const written = todo.find((x) => x.id === fresh);
  /** A day of the last week by its name, an older one by its date. */
  const since = (x: string) => (x > addDays(today, -7) ? weekday(x, lang) : longDate(x, lang));

  return (
    <div className="screen">
      <div className={`side ${open ? "" : "off"}`}>
        <Ribbon t={t} time={time} tasks={tasks} pieces={pieces} range={range} open={() => void api.openFull("review")} />
        <main>
          <header>
            <h1>{dayTitle(today, lang)}</h1>
            <p className="soft">
              <span>{longDate(today, lang)}</span>
              {day && day.phase !== "before" && <span>{t.active(span(day.active))}</span>}
            </p>
          </header>

          {day?.away && <WelcomeBack t={t} away={day.away} run={run} />}
          {day?.focus?.asking && current && <BackToWork t={t} title={current.title} run={run} />}
          {day?.paused_at && (
            <section className="start">
              <p>{t.onBreak(day.paused_at)}</p>
              <div className="buttons">
                <button className="filled" onClick={() => workday("continue")}>
                  {t.back}
                </button>
              </div>
            </section>
          )}
          {choosing && <StartDay t={t} tasks={todo} run={run} start={start} skip={() => setSkipped(today)} />}
          {outside && !choosing && (
            <section className="start">
              {day.ended_by_itself && <p>{t.dayEnded(day.ended_by_itself)}</p>}
              {day.phase === "ended" && (
                <button className="link" onClick={() => void api.openFull("review")}>
                  {t.seeDay}
                </button>
              )}
              <button className={large || day.phase === "ended" ? "outlined" : "filled"} onClick={start}>
                {t.startDay}
              </button>
            </section>
          )}

          {large && <Now key={large.id} t={t} quiet={!!day?.paused_at} focus={working ? { now: day.focus } : null} task={large} tomorrow={tomorrow} run={run} remove={(x) => void remove(x)} />}
          {all && tasks.length === 0 && <p className="empty">{t.nothingToday}</p>}
          {!choosing && list.length > 0 && <TaskList t={t} tasks={list} tomorrow={tomorrow} next={current ? undefined : large} fresh={fresh} since={since} run={run} remove={(x) => void remove(x)} />}
          {tasks.length > 0 && tasks.every((x) => x.status === "done") && <p className="soft done-line">{t.allDone}</p>}

          <form className="quick field" onSubmit={quickAdd}>
            <input value={title} maxLength={200} placeholder={t.quickAdd} aria-label={t.quickAdd} onChange={(e) => setTitle(e.target.value)} />
          </form>
          {written && (
            <div className="fresh">
              {written.minutes ? (
                <>
                  <span className="soft">{`${written.minutes} ${t.minWord}`}</span>
                  <button className="small strong link" onClick={() => void run(api.status(written.id, "doing"))}>
                    {t.startNow}
                  </button>
                </>
              ) : (
                <>
                  <span className="soft ask">{t.timerFor}</span>
                  <Lengths t={t} choose={(m) => void run(api.minutes(written.id, m))} />
                </>
              )}
            </div>
          )}

          {ideas.length > 0 && (
            <section className="ideas">
              <p className="soft">{t.suggestedBy([...new Set(ideas.map((x) => x.source))].join(", "))}</p>
              <ul>
                {ideas.map((x) => (
                  <li key={x.id}>
                    <p className="title">{x.title}</p>
                    <p className="soft title">{[x.why, x.minutes && `${x.minutes} ${t.minWord}`].filter(Boolean).join(" · ")}</p>
                    <button className="small strong" aria-label={t.addSuggestion(x.title)} onClick={() => void run(api.answer(x.id, true))}>
                      {t.addShort}
                    </button>
                    <button className="small" aria-label={t.noSuggestion(x.title)} onClick={() => void run(api.answer(x.id, false))}>
                      {t.no}
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}

          <div className="below">
            {state.ai !== "none" && (
              <button className="small link" aria-disabled={asking} onClick={() => !asking && void suggest()}>
                {asking ? t.asking(t.ais[state.ai]) : t.suggest}
              </button>
            )}
            <button className="small link" onClick={() => void api.openFull(tomorrow)}>
              {t.tomorrow(planned)}
            </button>
          </div>

          <div className="notice" role="status">
            {notice && <p className="problem">{notice.text}</p>}
            {notice?.undo && (
              <button className="small strong link" onClick={notice.undo}>
                {t.undo}
              </button>
            )}
          </div>

          <footer>
            {(working || day?.paused_at) && (
              <div>
                {working && (
                  <button className="small" onClick={() => workday("pause")}>
                    {t.takeBreak}
                  </button>
                )}
                <button className="small" onClick={() => void end()}>
                  {t.endDay}
                </button>
              </div>
            )}
            <div>
              <button className="strong" onClick={() => void api.openFull(today)}>
                {t.schedule}
              </button>
              <button className="small" onClick={() => void run(api.pinTimer(!state.timer))}>
                {state.timer ? t.hideTimer : t.showTimer}
              </button>
            </div>
          </footer>
        </main>
      </div>
      <Knob t={t} open={open} toggle={toggle} knob={state.knob} time={time} pieces={pieces} range={range} paused={!!day?.paused_at} />
    </div>
  );
}
