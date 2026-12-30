import { api } from "../lib/api";
import { useActions, type App } from "../lib/useData";
import { Choices } from "./Choices";
import { WorkdaySettings } from "./WorkdaySettings";

export function Settings({ app }: { app: App }) {
  const { state, lang, t } = app;
  const { notice, run } = useActions(t);
  const theme = state.theme ?? "system";
  return (
    <div className="settings">
      <h1>{t.settings}</h1>
      <fieldset>
        <legend>{t.language}</legend>
        {(["en", "fr"] as const).map((x) => (
          <label key={x} lang={x}>
            <input type="radio" name="language" checked={lang === x} onChange={() => void run(api.prefer("language", x))} />
            {x === "en" ? "English" : "Français"}
          </label>
        ))}
      </fieldset>
      <fieldset>
        <legend>{t.appearance}</legend>
        {(["system", "light", "dark"] as const).map((x) => (
          <label key={x}>
            <input type="radio" name="theme" checked={theme === x} onChange={() => void run(api.prefer("theme", x))} />
            {t.themes[x]}
          </label>
        ))}
      </fieldset>
      {!state.basic && <WorkdaySettings app={app} run={run} />}
      <Choices app={app} run={run} />
      <label>
        <input type="checkbox" checked={state.autostart} onChange={(e) => void run(api.autostart(e.target.checked))} />
        {t.startup}
      </label>
      <p role="status" className="problem">
        {notice?.text}
      </p>
      <p>{state.ai === "none" ? t.data : t.dataAi(t.ais[state.ai])}</p>
      <p className="soft">{t.version(state.version)}</p>
      <button className="outlined" onClick={() => void api.quit()}>
        {t.quit}
      </button>
    </div>
  );
}
