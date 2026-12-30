import { api } from "../lib/api";
import { useActions, type App } from "../lib/useData";
import { Choices } from "./Choices";

export function Welcome({ app, done }: { app: App; done: () => void }) {
  const { t } = app;
  const { notice, run } = useActions(t);
  return (
    <div className="settings">
      <h1>{t.welcome}</h1>
      <p>{t.welcomeNote}</p>
      <Choices app={app} run={run} />
      <p role="status" className="problem">
        {notice?.text}
      </p>
      <button className="filled" onClick={async () => (await run(api.prefer("welcomed", "1"))) && done()}>
        {t.ready}
      </button>
    </div>
  );
}
