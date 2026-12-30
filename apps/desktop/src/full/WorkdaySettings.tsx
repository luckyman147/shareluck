import { useState } from "react";
import { api } from "../lib/api";
import { useDay, type App } from "../lib/useData";

interface Props {
  app: App;
  run: (action: Promise<unknown>) => Promise<boolean>;
}

/** Recording on or off, when the person counts as away, and deleting everything. */
export function WorkdaySettings({ app: { state, t }, run }: Props) {
  const day = useDay(state.today);
  const [step, setStep] = useState<"" | "sure" | "gone">("");
  return (
    <fieldset>
      <legend>{t.workday}</legend>
      <label className="explained">
        <input type="checkbox" checked={day?.tracking === "yes"} onChange={(e) => void run(api.accept(e.target.checked))} />
        <span>
          {t.record}
          <span className="soft">{t.recordNote}</span>
        </span>
      </label>
      {day?.tracking === "yes" && (
        <label>
          {t.awayAfter}
          <select className="hour" value={state.idle_minutes} onChange={(e) => void run(api.prefer("idle_minutes", e.target.value))}>
            {[2, 3, 5, 10, 15].map((m) => (
              <option key={m} value={m}>
                {t.min(m)}
              </option>
            ))}
          </select>
        </label>
      )}
      {day?.tracking === "yes" && (
        <label className="explained">
          <input type="checkbox" checked={state.focus_browsers} onChange={(e) => void run(api.prefer("focus_browsers", e.target.checked ? "1" : "0"))} />
          <span>
            {t.focusBrowsers}
            <span className="soft">{t.focusBrowsersNote}</span>
          </span>
        </label>
      )}
      {step === "sure" ? (
        <div role="alertdialog" aria-label={t.forgetSure}>
          <p>{t.forgetSure}</p>
          <div className="answers">
            <button className="outlined" onClick={async () => setStep((await run(api.forget())) ? "gone" : "")}>
              {t.forgetYes}
            </button>
            <button autoFocus onClick={() => setStep("")}>
              {t.cancel}
            </button>
          </div>
        </div>
      ) : (
        <div className="answers">
          <button className="link" onClick={() => setStep("sure")}>
            {t.forget}
          </button>
          <span role="status">{step === "gone" && t.forgotten}</span>
        </div>
      )}
    </fieldset>
  );
}
