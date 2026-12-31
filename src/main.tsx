import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { TabShell } from "./components/TabShell";
import { shouldRenderTabShell } from "./utils/tauri";
import "./index.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {shouldRenderTabShell() ? <TabShell /> : <App />}
  </React.StrictMode>
);
