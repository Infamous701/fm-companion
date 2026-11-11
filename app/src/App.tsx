import { useEffect, useState } from "react";
import { CurrencyPicker } from "./components/CurrencyPicker";
import { Sidebar, type View } from "./components/Sidebar";
import { ThemeToggle } from "./components/ThemeToggle";
import { AppProvider, useApp } from "./lib/context";
import { describeScan } from "./lib/scanBar";
import { applyTheme, loadTheme, saveTheme, type Theme } from "./lib/theme";
import { Players } from "./views/Players";
import { Summary } from "./views/Summary";
import { Verify } from "./views/Verify";

const TITLES: Record<View, { title: string; note: string }> = {
  players: { title: "Players", note: "Filter, sort and open any player in the save" },
  verify: { title: "Verify data", note: "Compare what is stored with what FM shows" },
  summary: { title: "Database", note: "What the last scan stored" },
};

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
  const t = TITLES[view];
  const problem = describeScan(scan);

  useEffect(() => {
    applyTheme(theme);
    saveTheme(theme);
  }, [theme]);

  return (
    <div className="app">
      <Sidebar view={view} onView={setView} />
      <div className="main">
        <header className="topbar">
          <h1 className="page-title">
            {t.title}
            <small>{t.note}</small>
          </h1>
          <CurrencyPicker />
          <ThemeToggle theme={theme} onChange={setTheme} />
        </header>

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

        <main className="page">
          {/* kept mounted, so the filters and the page survive a visit to another screen */}
          <div hidden={view !== "players"}>
            <Players />
          </div>
          {view === "verify" && <Verify />}
          {view === "summary" && <Summary />}
        </main>
      </div>
    </div>
  );
}
