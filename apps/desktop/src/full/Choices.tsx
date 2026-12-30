import { useState } from "react";
import { api, type Ai } from "../lib/api";
import type { App } from "../lib/useData";

interface Props {
  app: App;
  run: (action: Promise<unknown>) => Promise<boolean>;
}

/** The choices shown at first start. They stay in Settings. */
export function Choices({ app: { state, t }, run }: Props) {
  const [connecting, setConnecting] = useState<Ai | null>(null);
  const [dayEnd, setDayEnd] = useState(state.day_end);
  const chooseAi = async (ai: Ai) => {
    setConnecting(ai);
    await run(api.chooseAi(ai));
    setConnecting(null);
  };
  return (
    <>
      {!state.basic && (<fieldset>
        <legend>{t.sidebar}</legend>
        {(["float", "space"] as const).map((x) => (
          <label key={x} className="explained">
            <input type="radio" name="pin" checked={state.pin === x} onChange={() => void run(api.prefer("pin", x))} />
            <span>
              {t.pins[x]}
              <span className="soft">{t.pinsNote[x]}</span>
            </span>
          </label>
        ))}
        {state.pin === "float" && (
          <label className="explained">
            <input type="checkbox" checked={state.slide} onChange={(e) => void run(api.prefer("slide", e.target.checked ? "1" : "0"))} />
            <span>
              {t.slide}
              <span className="soft">{t.slideNote}</span>
            </span>
          </label>
        )}
      </fieldset>)}
      <fieldset>
        <legend>{t.timer}</legend>
        <label className="explained">
          <input type="checkbox" checked={state.timer} onChange={(e) => void run(api.pinTimer(e.target.checked))} />
          <span>
            {t.pinTimer}
            <span className="soft">{t.pinTimerNote}</span>
          </span>
        </label>
        <label>
          {t.dayEnds}
          <input
            type="time"
            className="hour"
            value={dayEnd}
            onChange={(e) => {
              setDayEnd(e.target.value);
              if (e.target.value) void run(api.prefer("day_end", e.target.value));
            }}
            onBlur={() => setDayEnd(state.day_end)}
          />
        </label>
      </fieldset>
      {!state.basic && (<fieldset disabled={connecting !== null}>
        <legend>{t.ai}</legend>
        {(["none", "claude", "opencode"] as const).map((x) => (
          <label key={x} className="explained">
            <input type="radio" name="ai" checked={(connecting ?? state.ai) === x} onChange={() => void chooseAi(x)} />
            <span>
              {t.ais[x]}
              {x === "none" && <span className="soft">{t.aiNoneNote}</span>}
              {connecting === x && x !== "none" && <span className="soft">{t.connecting}</span>}
              {connecting === null && state.ai === x && x !== "none" && <span className="soft">{t.connected(t.ais[x])}</span>}
            </span>
          </label>
        ))}
        <p className="soft">{t.aiNote}</p>
      </fieldset>)}
    </>
  );
}
