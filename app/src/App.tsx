import { useEffect, useState } from "react";
import { TopBar, type View } from "./components/TopBar";
import { AppProvider, useApp } from "./lib/context";
import { describeScan } from "./lib/scanBar";
import { applyTheme, loadTheme, saveTheme, watchSystemTheme, type Theme } from "./lib/theme";
import { Players } from "./views/Players";
import { Summary } from "./views/Summary";
import { Verify } from "./views/Verify";

export function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}

function Shell() {
  const [view, setView] = useState<View>("players");
  const [theme, setTheme] = useState<Theme>(loadTheme);
  const { scan, rescan } = useApp();
  const problem = describeScan(scan);

  useEffect(() => {
    applyTheme(theme);
    saveTheme(theme);
    // "System" follows the device, so re-apply when it switches between dark and light.
    return theme === "system" ? watchSystemTheme(() => applyTheme(theme)) : undefined;
  }, [theme]);

  return (
    <div className="app">
      <TopBar view={view} onView={setView} theme={theme} onTheme={setTheme} />

      {problem?.tone === "problem" && (
        <div className="banner" role="alert">
          <span>
            <strong>The scan failed.</strong> {problem.text}
          </span>
          <button className="btn" onClick={rescan}>
            Try again
          </button>
        </div>
      )}

      <main className={view === "players" ? "page wide" : "page"}>
        {/* kept mounted, so the filters and the page survive a visit to another screen */}
        <div className="players-view" hidden={view !== "players"}>
          <Players />
        </div>
        {view === "verify" && <Verify />}
        {view === "summary" && <Summary />}
      </main>
    </div>
  );
}
