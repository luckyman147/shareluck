import { createRoot } from "react-dom/client";
import { useApp } from "../lib/useData";
import "../theme.css";
import { TimerBox } from "./TimerBox";
import "./timer.css";

function Root() {
  const app = useApp();
  return app && <TimerBox app={app} />;
}

createRoot(document.getElementById("root")!).render(<Root />);
