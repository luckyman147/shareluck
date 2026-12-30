import { api, type DayState } from "../lib/api";
import type { Texts } from "../lib/texts";
import { span } from "../lib/timer";

interface Props {
  t: Texts;
  away: NonNullable<DayState["away"]>;
  run: (action: Promise<unknown>) => Promise<boolean>;
}

/** Asks once what a time away was. Without an answer it stays a break. */
export function WelcomeBack({ t, away, run }: Props) {
  return (
    <section className="back" role="status">
      <p>{away.minutes < 60 ? t.wasAway(away.minutes) : t.wasAwayLong(span(away.minutes * 60))}</p>
      <div className="choices">
        {(["break", "meeting", "work"] as const).map((x) => (
          <button key={x} className="small" onClick={() => void run(api.away(away.id, x))}>
            {t.awayAs[x]}
          </button>
        ))}
      </div>
    </section>
  );
}
