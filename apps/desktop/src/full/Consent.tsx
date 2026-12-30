import { api } from "../lib/api";
import { useActions, type App } from "../lib/useData";

/** Says what is recorded before anything is. */
export function Consent({ app: { t }, done }: { app: App; done: () => void }) {
  const { notice, run } = useActions(t);
  const answer = async (yes: boolean) => {
    if (await run(yes ? api.accept(true).then(() => api.workday("start")) : api.accept(false))) done();
  };
  return (
    <div className="settings consent">
      <h1>{t.consent}</h1>
      <p>{t.consentWhy}</p>
      <h2>{t.recorded}</h2>
      <ul>
        {t.recordedList.map((x) => (
          <li key={x}>{x}</li>
        ))}
      </ul>
      <h2>{t.never}</h2>
      <ul>
        {t.neverList.map((x) => (
          <li key={x}>{x}</li>
        ))}
      </ul>
      <p>{t.consentWhere}</p>
      <p role="status" className="problem">
        {notice?.text}
      </p>
      <div className="answers">
        <button className="filled" onClick={() => void answer(true)}>
          {t.accept}
        </button>
        <button onClick={() => void answer(false)}>{t.refuse}</button>
      </div>
    </div>
  );
}
