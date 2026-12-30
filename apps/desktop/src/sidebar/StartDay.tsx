import { api, type Task } from "../lib/api";
import type { Texts } from "../lib/texts";

interface Props {
  t: Texts;
  tasks: Task[];
  run: (action: Promise<unknown>) => Promise<boolean>;
  start: () => void;
  skip: () => void;
}

/** The first screen of the day: what matters most, then start. */
export function StartDay({ t, tasks, run, start, skip }: Props) {
  // Main tasks come first everywhere else. Here a tick must not move the lines under the mouse.
  const still = [...tasks].sort((a, b) => a.sort - b.sort);
  return (
    <section className="start">
      <h2>{t.chooseMain}</h2>
      <ul>
        {still.map((task) => (
          <li key={task.id}>
            <label>
              <input type="checkbox" checked={task.main} onChange={() => void run(api.main(task.id, !task.main))} />
              <span className="title">{task.title}</span>
            </label>
          </li>
        ))}
      </ul>
      <div className="buttons">
        <button className="filled" onClick={start}>
          {t.startDay}
        </button>
        <button onClick={skip}>{t.skip}</button>
      </div>
    </section>
  );
}
