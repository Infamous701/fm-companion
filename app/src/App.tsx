import { useEffect, useState } from "react";
import { TopBar, type View } from "./components/TopBar";
import { AppProvider, useApp } from "./lib/context";
import { describeScan } from "./lib/scanBar";
import type { PlayersAsk, PlayersRequest } from "./lib/search";
import { applyTheme, loadTheme, saveTheme, watchSystemTheme, type Theme } from "./lib/theme";
import { Players } from "./views/Players";
import { Clubs } from "./views/Clubs";
import { Staff } from "./views/Staff";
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
  const [request, setRequest] = useState<PlayersRequest | null>(null);
  const { scan, rescan } = useApp();
  /** The search box asks the Players screen to open a player or add filters, and takes the user there. */
  const toPlayers = (r: PlayersAsk) => {
    setRequest((prev) => ({ ...r, nonce: (prev?.nonce ?? 0) + 1 }) as PlayersRequest);
    setView("players");
  };
  const problem = describeScan(scan);

  useEffect(() => {
    applyTheme(theme);
    saveTheme(theme);
    // "System" follows the device, so re-apply when it switches between dark and light.
    return theme === "system" ? watchSystemTheme(() => applyTheme(theme)) : undefined;
  }, [theme]);

  return (
    <div className="app">
      <TopBar view={view} onView={setView} theme={theme} onTheme={setTheme} onRequest={toPlayers} />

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

      <main className={view === "players" || view === "staff" || view === "clubs" ? "page wide" : "page"}>
        {/* kept mounted, so the filters and the page survive a visit to another screen */}
        <div className="players-view" hidden={view !== "players"}>
          <Players request={request} />
        </div>
        {view === "staff" && <Staff />}
        {view === "clubs" && <Clubs />}
        {view === "verify" && <Verify />}
        {view === "summary" && <Summary />}
      </main>
    </div>
  );
}
