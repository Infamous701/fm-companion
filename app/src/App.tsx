import { useEffect, useRef, useState } from "react";
import { useTranslation } from "./i18n";
import { StartScreen } from "./components/StartScreen";
import { api } from "./lib/api";
import { NavProvider } from "./lib/nav";
import { TopBar, type View } from "./components/TopBar";
import { AppProvider, useApp } from "./lib/context";
import { ShortlistsProvider } from "./lib/shortlists";
import { CompareTrayProvider } from "./lib/compareTray";
import { CompareTraySheet } from "./components/CompareTray";
import { CloseConfirm } from "./components/CloseConfirm";
import { describeScan } from "./lib/scanBar";
import { VersionBanner } from "./components/VersionBanner";
import { ReportBugButton } from "./components/ReportBugButton";
import { ManagerBanner } from "./components/ManagerBanner";
import { SaveRenameBanner } from "./components/SaveRenameBanner";
import { UpdateBanner } from "./components/UpdateBanner";
import { updates } from "./lib/appUpdates";
import { loadAutoCheck, shouldCheckAtStart } from "./lib/updates";
import type { OpenRequest, PlayersRequest, SearchAsk } from "./lib/search";
import { applyTheme, loadTheme, saveTheme, watchSystemTheme, type ThemePrefs } from "./lib/theme";
import { Players } from "./views/Players";
import { Clubs } from "./views/Clubs";
import { Drawer } from "./components/Drawer";
import { OpenNation } from "./components/NationalProfileView";
import { Shortlists } from "./views/Shortlists";
import { Squad } from "./views/Squad";
import { Staff } from "./views/Staff";
import { Summary } from "./views/Summary";

export function App() {
  return (
    <AppProvider>
      <ShortlistsProvider>
        <CompareTrayProvider>
          <Shell />
        </CompareTrayProvider>
      </ShortlistsProvider>
    </AppProvider>
  );
}

function Shell() {
  const { t } = useTranslation(["screens", "common"]);
  const [view, setView] = useState<View>("players");
  // Mount Staff, Clubs and Squad lazily on first visit, then keep them mounted (like Players) so switching back is instant.
  const [staffMounted, setStaffMounted] = useState(false);
  const [clubsMounted, setClubsMounted] = useState(false);
  const [squadMounted, setSquadMounted] = useState(false);
  useEffect(() => {
    if (view === "staff") setStaffMounted(true);
    if (view === "clubs") setClubsMounted(true);
    if (view === "squad") setSquadMounted(true);
  }, [view]);
  const [theme, setTheme] = useState<ThemePrefs>(loadTheme);
  const [request, setRequest] = useState<PlayersRequest | null>(null);
  // a staff or club profile the search box asked for; cleared once the screen has opened it, so a later visit
  // to the screen does not open it again
  const [staffOpen, setStaffOpen] = useState<OpenRequest | null>(null);
  const [clubOpen, setClubOpen] = useState<OpenRequest | null>(null);
  // a nation's national teams, in a drawer over the screen on show (from the search box, or a profile outside a list)
  const [nationUid, setNationUid] = useState<number | null>(null);
  const nonce = useRef(0);
  const { scan, rescan } = useApp();
  // the compact borderless start window stays up until the app has what it needs, then expands into the main window
  const [starting, setStarting] = useState(() => {
    try {
      return sessionStorage.getItem("fm.entered") !== "1";
    } catch {
      return true;
    }
  });
  const finishStartup = () => {
    try {
      sessionStorage.setItem("fm.entered", "1");
    } catch {
      // ignore storage errors
    }
    void api.enterMainWindow().catch(() => {});
    setStarting(false);
  };
  // the layout warning the user dismissed (its sentence names the versions): hidden until the app restarts
  const [dismissedWarning, setDismissedWarning] = useState<string | null>(null);
  const onView = (v: View) => {
    setNationUid(null);
    setView(v);
  };
  /** The search box asks for a player, filters, a member of staff or a club, and takes the user to that screen. */
  const onSearch = (r: SearchAsk) => {
    nonce.current += 1;
    if (r.kind === "nation") {
      setNationUid(r.uid);
      return;
    }
    setNationUid(null);
    if (r.kind === "staff" || r.kind === "staffFilters") {
      setStaffOpen(
        r.kind === "staff"
          ? { uid: r.uid, filters: [], nonce: nonce.current }
          : { uid: null, filters: r.filters, columns: r.columns, replace: r.replace, sort: r.sort, nonce: nonce.current },
      );
      setView("staff");
    } else if (r.kind === "club" || r.kind === "clubFilters") {
      setClubOpen(r.kind === "club" ? { uid: r.uid, filters: [], nonce: nonce.current } : { uid: null, filters: r.filters, columns: r.columns, nonce: nonce.current });
      setView("clubs");
    } else {
      setRequest({ ...r, nonce: nonce.current } as PlayersRequest);
      setView("players");
    }
  };
  const openNation = (uid: number) => setNationUid(uid);
  const problem = describeScan(scan);
  // what Report a bug on the scan-failed banner did (the diagnostics copied, where to paste them); a new problem clears it
  const [reportNote, setReportNote] = useState<string | null>(null);
  useEffect(() => setReportNote(null), [problem?.text]);

  useEffect(() => {
    applyTheme(theme);
    saveTheme(theme);
    // "System (Auto)" follows the device, switching between the user's chosen Dark and Light pair.
    return theme.auto ? watchSystemTheme(() => applyTheme(theme)) : undefined;
  }, [theme]);

  // Look for a newer version a few seconds after the app opens (built app only, unless turned off in Settings);
  // a failure stays quiet. The banner (UpdateBanner) offers what it finds.
  useEffect(() => {
    if (!shouldCheckAtStart(import.meta.env.DEV, loadAutoCheck())) return;
    const timer = window.setTimeout(() => void updates.check(true), 5000);
    return () => window.clearTimeout(timer);
  }, []);

  if (starting) {
    return (
      <div className="app">
        <StartScreen onFinished={finishStartup} />
      </div>
    );
  }

  return (
    <div className="app">
      <TopBar view={view} onView={onView} theme={theme} onTheme={setTheme} onRequest={onSearch} />

      <UpdateBanner />

      <SaveRenameBanner />

      {problem?.tone === "problem" && (
        <div className="banner" role="alert">
          <span className="banner-body">
            <span>
              <strong>{t("screens:shell.scanFailedHeading")}</strong> {problem.detail} {problem.text}
            </span>
            {reportNote && (
              <span className="banner-detail" role="status">
                {reportNote}
              </span>
            )}
          </span>
          <span className="banner-actions">
            <ReportBugButton onNote={setReportNote} />
            <button className="btn" onClick={rescan}>
              {t("common:common.retry")}
            </button>
          </span>
        </div>
      )}

      {problem?.managers && <ManagerBanner text={problem.text} managers={problem.managers} onRetry={rescan} />}

      {problem?.technical !== undefined && <VersionBanner text={problem.text} technical={problem.technical} onRetry={rescan} />}

      {problem?.warning && dismissedWarning !== problem.warning && (
        <div className="banner warn" role="alert">
          <span>
            <strong>{t("common:banners.version.heading")}</strong> {problem.warning}
          </span>
          <button className="btn" onClick={() => setDismissedWarning(problem.warning ?? null)}>
            {t("common:common.dismiss")}
          </button>
        </div>
      )}

      <NavProvider value={{
        openPlayer: (uid) => onSearch({ kind: "open", uid }),
        openClub: (uid) => onSearch({ kind: "club", uid }),
        openNation,
        openPlayers: (filters, columns, sort) => onSearch({ kind: "filters", filters, columns, replace: true, sort }),
        openStaff: (filters, columns, sort) => onSearch({ kind: "staffFilters", filters, columns, replace: true, sort }),
      }}>
      <main className={view === "players" || view === "staff" || view === "clubs" || view === "shortlists" ? "page wide" : "page"}>
        {/* kept mounted, so the filters and the page survive a visit to another screen */}
        <div className="players-view" hidden={view !== "players"}>
          <Players request={request} active={view === "players"} />
        </div>
        {staffMounted && (
          <div className="players-view" hidden={view !== "staff"}>
            <Staff open={staffOpen} onOpened={() => setStaffOpen(null)} active={view === "staff"} />
          </div>
        )}
        {clubsMounted && (
          <div className="players-view" hidden={view !== "clubs"}>
            <Clubs open={clubOpen} onOpened={() => setClubOpen(null)} active={view === "clubs"} />
          </div>
        )}
        {squadMounted && (
          <div hidden={view !== "squad"}>
            <Squad active={view === "squad"} onBrowseClubs={() => onView("clubs")} />
          </div>
        )}
        {view === "shortlists" && <Shortlists />}
        {view === "summary" && <Summary />}
      </main>

      {/* rendered after <main> so app-level drawers stack above any open screen drawer at the same z-index */}
      <CompareTraySheet onOpen={(kind, uid) => onSearch(kind === "player" ? { kind: "open", uid } : { kind: "staff", uid })} />
      <CloseConfirm />

      {nationUid !== null && (
        <Drawer title={t("screens:shell.nationalTeamsDrawer")} onClose={() => setNationUid(null)}>
          <OpenNation uid={nationUid} />
        </Drawer>
      )}
      </NavProvider>
    </div>
  );
}
