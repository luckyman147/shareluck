import type { Texts } from "./texts";
import { LENGTHS } from "./timer";

/** Quick lengths for a task. Choosing one is optional. */
export function Lengths({ t, choose }: { t: Texts; choose: (minutes: number) => void }) {
  return (
    <div className="lengths" role="group" aria-label={t.timerFor}>
      {LENGTHS.map((m) => (
        <button key={m} className="small" aria-label={t.min(m)} onClick={() => choose(m)}>
          {m}
        </button>
      ))}
      <span className="soft">{t.minWord}</span>
    </div>
  );
}
