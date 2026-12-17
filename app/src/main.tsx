import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./i18n";
import { App } from "./App";
import { api } from "./lib/api";
import { applyTheme, loadTheme } from "./lib/theme";
import "./styles.css";

applyTheme(loadTheme());

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

// The window starts hidden (no blank white window while the page loads); show it once the first screen is drawn.
// (In a plain browser there is no window to show, and the call fails quietly.)
requestAnimationFrame(() => requestAnimationFrame(() => void api.showWindow().catch(() => {})));
