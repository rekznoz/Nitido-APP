import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import Launcher from "./Launcher";
import "./index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {getCurrentWindow().label === "launcher" ? <Launcher /> : <App />}
  </StrictMode>,
);
