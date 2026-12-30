import { createRoot } from "react-dom/client";
import { useApp } from "../lib/useData";
import "../theme.css";
import { Sidebar } from "./Sidebar";
import "./sidebar.css";

function Root() {
  const app = useApp();
  return app && <Sidebar app={app} />;
}

createRoot(document.getElementById("root")!).render(<Root />);
