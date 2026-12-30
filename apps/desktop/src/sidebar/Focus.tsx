import { useState } from "react";
import { api, type DayState, type Task } from "../lib/api";
import type { Texts } from "../lib/texts";
import { left, seconds } from "../lib/timer";

type Run = (action: Promise<unknown>) => Promise<boolean>;

/** Starts a focus session, or says until when it lasts. */
export function FocusLine({ t, task, focus, run, close }: { t: Texts; task: Task; focus: DayState["focus"]; run: Run; close: () => void }) {
  const [busy, setBusy] = useState(false);
  if (focus)
    return (
      <p className="focus">
        <span>{t.focusUntil(focus.until)}</span>
        <button className="small link" onClick={() => void run(api.focus(null, null))}>
          {t.endFocus}
        </button>
      </p>
    );
  const own = Math.ceil((left(task, seconds()) ?? 0) / 60);
  const start = async (minutes: number | null) => {
    setBusy(true);
    if (await run(api.focus(task.id, minutes))) close();
    setBusy(false);
  };
  return (
    <div className="focus">
      <span className="soft">{t.focusFor}</span>
      <span className="lengths">
        {[25, 50].map((m) => (
          <button key={m} disabled={busy} aria-label={t.min(m)} onClick={() => void start(m)}>
            {m}
          </button>
        ))}
        {own > 0 && own !== 25 && own !== 50 && (
          <button disabled={busy} aria-label={t.min(own)} onClick={() => void start(null)}>
            {own}
          </button>
        )}
        <span className="soft">{t.minWord}</span>
      </span>
    </div>
  );
}

/** After three minutes in a distracting app: one quiet line. */
export function BackToWork({ t, title, run }: { t: Texts; title: string; run: Run }) {
  return (
    <section className="back" role="status">
      <p className="title">{t.backTo(title)}</p>
      <div className="choices">
        <button className="small" onClick={() => void run(api.answerFocus(false))}>
          {t.goBack}
        </button>
        <button className="small" onClick={() => void run(api.answerFocus(true))}>
          {t.forWork}
        </button>
      </div>
    </section>
  );
}
