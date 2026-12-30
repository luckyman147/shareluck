import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { Lengths } from "../lib/Lengths";
import { countdown, dayLeft, left, seconds } from "../lib/timer";
import { useActions, useDay, useEvery, useTasks, type App } from "../lib/useData";

/** The small box on the screen: the time left for the current task, or for the day. */
export function TimerBox({ app: { state, t } }: { app: App }) {
  const tasks = useTasks(state.today, state.today);
  const focus = useDay(state.today)?.focus;
  const { notice, run } = useActions(t);
  const [side, setSide] = useState<"task" | "day" | null>(null);
  useEvery(1000);

  const current = tasks?.find((x) => x.status === "doing");
  const next = tasks?.find((x) => x.status === "todo");
  const rest = current ? left(current, seconds()) : null;
  const up = rest !== null && rest <= 0 && current?.running_since !== null;

  const asking = !!focus?.asking && current?.id === focus.task;
  const needed = up || asking;

  // It also appears by itself when a time is up, or during a focus session. Then it leaves again after the answer.
  const wasUp = useRef(false);
  useEffect(() => {
    if (needed) {
      wasUp.current = true;
      setSide("task");
    } else if (tasks && wasUp.current) {
      wasUp.current = false;
      if (!state.timer) void api.pinTimer(false);
    }
  }, [needed, tasks, state.timer]);

  if (!tasks) return null;
  const shown = side ?? (current ? "task" : "day");

  const task = () => {
    if (asking && !up)
      return (
        <>
          <p className="what" title={current.title} data-tauri-drag-region>{t.backTo(current.title)}</p>
          <div className="line">
            <button className="strong" onClick={() => void run(api.answerFocus(false))}>
              {t.goBack}
            </button>
            <button onClick={() => void run(api.answerFocus(true))}>{t.forWork}</button>
          </div>
        </>
      );
    if (!current)
      return (
        <>
          <p className="what" data-tauri-drag-region>{next ? next.title : t.noTask}</p>
          {next && (
            <div className="line">
              <span className="soft" data-tauri-drag-region>{t.nextTask}</span>
              <button className="strong" onClick={() => void run(api.status(next.id, "doing"))}>
                {t.start}
              </button>
            </div>
          )}
        </>
      );
    return (
      <>
        <p className="what" title={current.title} data-tauri-drag-region>{current.title}</p>
        {rest === null ? (
          <Lengths t={t} choose={(m) => void run(api.minutes(current.id, m))} />
        ) : (
          <div className="line">
            <span className={up ? "big words" : "big"} data-tauri-drag-region>{up ? t.timeUp : countdown(rest)}</span>
            {rest <= 0 ? (
              <>
                <button onClick={() => void run(api.moreTime(current.id))}>{t.fiveMore}</button>
                <button className="strong" onClick={() => void run(api.status(current.id, "done"))}>
                  {t.finishShort}
                </button>
              </>
            ) : (
              <button className="strong" onClick={() => void run(api.runTimer(current.id, current.running_since === null))}>
                {current.running_since === null ? t.goOn : t.pause}
              </button>
            )}
          </div>
        )}
      </>
    );
  };
  const day = () => {
    const rest = dayLeft(state.day_end, new Date());
    return (
      <>
        <p className="what" data-tauri-drag-region>{t.untilDayEnd(state.day_end)}</p>
        <div className="line">
          <span className={rest ? "big" : "big words"} data-tauri-drag-region>{rest ? countdown(rest) : t.dayOver}</span>
        </div>
      </>
    );
  };

  return (
    <div className={`box ${up ? "up" : ""}`} data-tauri-drag-region>
      <div className="top" data-tauri-drag-region>
        {(["task", "day"] as const).map((x) => (
          <button key={x} className="small" aria-pressed={shown === x} onClick={() => setSide(x)}>
            {t.sides[x]}
          </button>
        ))}
        <button className="small hide" aria-label={t.hideTimer} onClick={() => void api.pinTimer(false)}>
          {t.hideShort}
        </button>
      </div>
      {shown === "task" ? task() : day()}
      <p className="sr" role="status">
        {up ? `${t.timeUp}. ${current?.title}` : asking ? t.backTo(current.title) : notice?.text}
      </p>
    </div>
  );
}
