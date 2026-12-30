import type { Piece, Task } from "../lib/api";
import { minutes } from "../lib/dates";
import { colour, hhmm, share, type Range } from "../lib/strip";
import type { Texts } from "../lib/texts";

interface Props {
  t: Texts;
  time: string;
  tasks: Task[];
  pieces: Piece[];
  range: Range;
  /** Opens the page with the totals in words. */
  open: () => void;
}

/** The day from morning to evening. Each colour is a kind of work, empty is time not recorded. */
export function Ribbon({ t, time, tasks, pieces, range, open }: Props) {
  const now = minutes(time);
  const at = (m: number) => `${((m - range.start) / (range.end - range.start)) * 100}%`;
  // At the very end of the day there is no room under the line, so the time goes above it.
  const late = (now - range.start) / (range.end - range.start) > 0.97;
  // Minutes that the time label covers. A longer day is drawn smaller.
  const room = 25 * ((range.end - range.start) / 600);
  const hours: number[] = [];
  for (let m = range.start + 60; m < range.end; m += 60) hours.push(m);
  return (
    <button className="ribbon" aria-label={`${t.ribbon(time)}. ${t.seeDay}`} onClick={open}>
      <div className="strip" title={t.seeDay}>
        {pieces.map((x) => {
          const { from, to } = share(x, range);
          return <i key={x.start} title={t.piece(t.categories[x.category], hhmm(x.start), hhmm(x.end))} style={{ top: `${from * 100}%`, height: `${(to - from) * 100}%`, background: colour(x.category) }} />;
        })}
      </div>
      {hours.map((m) => (
        // An hour too close to the current time would overlap it.
        <span key={m} className="hour" style={{ top: at(m) }}>
          {m - now > (late ? 14 : room) || now - m > (late ? room : 14) ? m / 60 : ""}
        </span>
      ))}
      {tasks
        .filter((task) => task.time && task.status !== "done")
        .map((task) => (
          <div key={task.id} className="mark" title={`${task.time} ${task.title}`} style={{ top: at(minutes(task.time!)) }} />
        ))}
      <div className={`now ${late ? "late" : ""}`} style={{ top: at(now) }}>
        <span>{time}</span>
      </div>
    </button>
  );
}
