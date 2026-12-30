import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { on } from "../lib/api";
import { isDay } from "../lib/dates";
import { useApp, type App } from "../lib/useData";
import "../theme.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./full.css";
import { Consent } from "./Consent";
import { Review } from "./Review";
import { Schedule } from "./Schedule";
import { Settings } from "./Settings";
import { Welcome } from "./Welcome";

const asked = window.location.hash.slice(1);

type Page = "schedule" | "review" | "settings" | "welcome" | "consent";
const isPage = (text: string): text is Exclude<Page, "schedule"> => ["review", "settings", "welcome", "consent"].includes(text);

function Full({ app }: { app: App }) {
  const { t, state } = app;
  const [page, setPage] = useState<Page>(isPage(asked) ? asked : "schedule");
  const [day, setDay] = useState(isDay(asked) ? asked : state.today);
  /** The day on the page about one day. Null is today, also after midnight. */
  const [reviewed, setReviewed] = useState<string | null>(null);
  useEffect(
    () =>
      on<string>("show-day", (x) => {
        if (x === "review") setReviewed(null);
        if (isPage(x)) return setPage(x);
        setPage("schedule");
        setDay(x);
      }),
    [],
  );
  if (page === "welcome" || page === "consent")
    return (
      <div className="page">
        <main>
          {page === "welcome" ? <Welcome app={app} done={() => setPage("schedule")} /> : <Consent app={app} done={() => void getCurrentWindow().close()} />}
        </main>
      </div>
    );
  return (
    <div className="page">
      <nav>
        {(["schedule", "review", "settings"] as const).map((x) => (
          <button key={x} aria-current={page === x ? "page" : undefined} onClick={() => setPage(x)}>
            {t[x]}
          </button>
        ))}
      </nav>
      <main>
        {page === "schedule" && <Schedule app={app} day={day} setDay={setDay} />}
        {page === "review" && <Review app={app} day={reviewed ?? state.today} setDay={(x) => setReviewed(x === state.today ? null : x)} />}
        {page === "settings" && <Settings app={app} />}
      </main>
    </div>
  );
}

function Root() {
  const app = useApp();
  return app && <Full app={app} />;
}

createRoot(document.getElementById("root")!).render(<Root />);
