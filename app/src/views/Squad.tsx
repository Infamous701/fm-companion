import { useEffect, useRef, useState } from "react";
import type { BackLineFilter, ClubRow, DepthEntry, DevelopmentRange, OtherPosition, PinnedPlayer, SlotPick, SquadAnalysisView, SquadDevelopmentView, SquadMode, SquadOverview as SquadOverviewData, SquadView, StaffSquadView } from "../bindings";
import { ListBadge, ListPhoto } from "../components/Badge";
import { NoClubState } from "../components/NoClubState";
import { BetterOptions } from "../components/BetterOptions";
import { CompareButton } from "../components/CompareButton";
import { CompareTrayBar } from "../components/CompareTray";
import { Dropdown } from "../components/Dropdown";
import { Drawer } from "../components/Drawer";
import { InjuryTag } from "../components/InjuryTag";
import { OpenPerson, OpenPlace } from "../components/ClubProfileView";
import { Star } from "../components/Star";
import { SquadAnalysis } from "../components/SquadAnalysis";
import { SquadDevelopment } from "../components/SquadDevelopment";
import { SquadHeader, type SquadTab } from "../components/SquadHeader";
import { SquadOverview, type BestXiLoad } from "../components/SquadOverview";
import { SquadPitch } from "../components/SquadPitch";
import { SquadAnalysisSkeleton, SquadScreenSkeleton, StaffSquadSkeleton } from "../components/SquadSkeletons";
import { StaffSquad } from "../components/StaffSquad";
import { api } from "../lib/api";
import { segmentKeyDown } from "../lib/tabs";
import { useApp } from "../lib/context";
import { formatMonthYear } from "../lib/format";
import { formatWage } from "../lib/money";
import {
  bestXiScope,
  BEST_XI_INJURED_KEY,
  BEST_XI_SHAPE_KEY,
  isBestXiInjured,
  isBestXiShape,
  OVERVIEW_OTHER_CLUB_TEXT,
  shownBestXi,
  type BestXiInjured,
  type BestXiSet,
  type BestXiShape,
} from "../lib/overview";
import { loadJson, saveJson } from "../lib/persist";
import { abilityBand, ratingBand } from "../lib/ratings";
import { formatScore } from "../lib/roles";
import {
  CONTRACT_WINDOWS,
  coverLabel,
  defaultDepthDesc,
  depthEntryTeamLabel,
  depthTeamGroups,
  awayCount,
  awayText,
  awayTitle,
  loanedInText,
  loanedInTitle,
  filterDepth,
  isAway,
  isDepthOrder,
  NEEDS_RESCAN_TEXT,
  NO_DEPTH_STATUS,
  NO_TACTIC_TEXT,
  NO_XI_TEXT,
  noXiPicked,
  otherTarget,
  resolvePick,
  roleTarget,
  sortDepth,
  tacticSourceText,
  slotEmptyText,
  slotTarget,
  toggleDepthTeam,
  type DepthOrder,
  type DepthStatusFilters,
  type Picked,
  type SquadViewChoice,
} from "../lib/squad";
import {
  type StaffCategoryTab,
} from "../lib/staffSquad";
import { useRefreshPulse } from "../lib/useRefreshPulse";
import { PlayerValue } from "../components/PlayerValue";

type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: SquadView | null };
type AnalysisLoad = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: SquadAnalysisView | null };
type StaffLoad = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: StaffSquadView | null };

/** One Best XI as cached per Judge by and injured setting. */
type BestXiEntry = BestXiSet;

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

const VIEW_KEY = "squad.view";
const TAB_KEY = "squad.tab";
const SELECTED_KEY = "squad.selected";
const PANEL_KEY = "squad.panel";
const STAFF_CATEGORY_KEY = "squad.staff.category";
const ANALYSIS_BACKLINE_KEY = "squad.analysis.backLine";
const ANALYSIS_ASYMMETRIC_KEY = "squad.analysis.asymmetric";
const DEPTH_STATUS_KEY = "squad.depth.status";
const DEPTH_ORDER_KEY = "squad.depth.order";
const DEPTH_ORDER_DESC_KEY = "squad.depth.orderDesc";
const isView = (v: unknown): v is SquadViewChoice => v === "now" || v === "forecast" || v === "pa";
const isTab = (v: unknown): v is SquadTab => v === "overview" || v === "players" || v === "analysis" || v === "staff";
const isPanel = (v: unknown): v is "depth" | "options" => v === "depth" || v === "options";
const isBackLine = (v: unknown): v is BackLineFilter => v === "all" || v === "back4" || v === "back3_or5";
const isBool = (v: unknown): v is boolean => typeof v === "boolean";
const isDepthStatus = (v: unknown): v is DepthStatusFilters => {
  if (typeof v !== "object" || v === null) return false;
  const o = v as Record<string, unknown>;
  return (
    typeof o.contract_ending === "boolean" &&
    typeof o.contract_ending_months === "number" &&
    Number.isFinite(o.contract_ending_months) &&
    typeof o.transfer_listed === "boolean" &&
    typeof o.loan_listed === "boolean" &&
    typeof o.on_loan === "boolean"
  );
};
const isStaffCategory = (v: unknown): v is StaffCategoryTab =>
  v === "Coaching" || v === "Recruitment" || v === "Medical";
const isCapsMap = (v: unknown): v is Record<string, number> =>
  typeof v === "object" &&
  v !== null &&
  Object.values(v as Record<string, unknown>).every((n) => typeof n === "number" && Number.isFinite(n) && n > 0);
const isPicked = (v: unknown): v is Picked => {
  if (typeof v !== "object" || v === null) return false;
  const o = v as Record<string, unknown>;
  return (
    typeof o.index === "number" &&
    Number.isInteger(o.index) &&
    o.index >= 0 &&
    (o.position === null || typeof o.position === "string") &&
    typeof o.other === "boolean"
  );
};

/**
 * The user's club: a header with its badge, nation and league; the best XI on a pitch in the shape of the user's own
 * tactic (read live from the game's memory); a card of club facts; and the depth of the slot picked, with cover and future
 * cover. Without a tactic there is no XI: the card and the reason are shown instead.
 */
export function Squad({ active = true, onBrowseClubs }: { active?: boolean; onBrowseClubs?: () => void } = {}) {
  const { dataVersion } = useApp();
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [squadUpdating, setSquadUpdating] = useState(false);
  const [analysisLoad, setAnalysisLoad] = useState<AnalysisLoad>({ state: "loading" });
  const [analysisUpdating, setAnalysisUpdating] = useState(false);
  const [staffLoad, setStaffLoad] = useState<StaffLoad>({ state: "loading" });
  const [staffUpdating, setStaffUpdating] = useState(false);
  const [club, setClub] = useState<ClubRow | null>(null);
  // the club's facts could not be read (the profile failed or found no club): Transfer targets then says so
  const [clubUnread, setClubUnread] = useState(false);
  /** The scan (`dataVersion-attempt`) the club's facts were loaded for. */
  const clubKeyRef = useRef<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [overview, setOverview] = useState<SquadOverviewData | null>(null);
  const [analysisAttempt, setAnalysisAttempt] = useState(0);
  const [staffAttempt, setStaffAttempt] = useState(0);
  // today's scores or everyone at his potential, remembered between visits
  const [mode, setMode] = useState<SquadViewChoice>(() => loadJson(VIEW_KEY, "now", isView));
  const [tab, setTab] = useState<SquadTab>(() => loadJson(TAB_KEY, "overview", isTab));
  const [analysisVisited, setAnalysisVisited] = useState<boolean>(() => tab === "analysis");
  const [backLine, setBackLine] = useState<BackLineFilter>(() =>
    loadJson(ANALYSIS_BACKLINE_KEY, "all", isBackLine),
  );
  const [allowAsymmetric, setAllowAsymmetric] = useState<boolean>(() =>
    loadJson(ANALYSIS_ASYMMETRIC_KEY, false, isBool),
  );
  const [depthStatus, setDepthStatus] = useState<DepthStatusFilters>(() =>
    loadJson(DEPTH_STATUS_KEY, NO_DEPTH_STATUS, isDepthStatus),
  );
  const [pinned, setPinned] = useState<PinnedPlayer[]>([]);
  const [pinnedClubUid, setPinnedClubUid] = useState<number | null>(null);
  const [staffVisited, setStaffVisited] = useState<boolean>(() => tab === "staff");
  // what is picked on the pitch: a slot (and its position, so a new scan or tab switch keeps the same position on show)
  const [selected, setSelected] = useState<Picked>(() =>
    loadJson(SELECTED_KEY, { index: 0, position: null, other: false }, isPicked),
  );
  const [openPerson, setOpenPerson] = useState<{ kind: "player" | "staff"; uid: number } | null>(null);
  const [openClub, setOpenClub] = useState<number | null>(null);
  // the panel under the club card: who covers the slot, or who could replace the starter
  const [panel, setPanel] = useState<"depth" | "options">(() => loadJson(PANEL_KEY, "depth", isPanel));
  const [staffCategory, setStaffCategory] = useState<StaffCategoryTab>(() =>
    loadJson(STAFF_CATEGORY_KEY, "Coaching", isStaffCategory),
  );
  const [staffCaps, setStaffCaps] = useState<Record<string, number>>({});
  const [overviewError, setOverviewError] = useState<string | null>(null);
  const [overviewAttempt, setOverviewAttempt] = useState(0);
  const [overviewVisited, setOverviewVisited] = useState<boolean>(() => tab === "overview");
  // the Best XI counts injured players or leaves them out; shared with the Analysis tab
  const [injured, setInjured] = useState<BestXiInjured>(() => loadJson(BEST_XI_INJURED_KEY, "all", isBestXiInjured));
  // the Overview card shows the app's Best XI or the user's picked XI (no refetch: both come in one answer)
  const [shape, setShape] = useState<BestXiShape>(() => loadJson(BEST_XI_SHAPE_KEY, "best", isBestXiShape));
  const [bestXi, setBestXi] = useState<BestXiLoad>({ state: "loading" });
  const [bestXiAttempt, setBestXiAttempt] = useState(0);
  const [devRange, setDevRange] = useState<DevelopmentRange>("all");
  const [devData, setDevData] = useState<SquadDevelopmentView | null>(null);
  const [devLoading, setDevLoading] = useState(false);
  const [devError, setDevError] = useState<string | null>(null);
  const [devAttempt, setDevAttempt] = useState(0);
  // what the Best XI shown was asked for (scan, attempts, Judge by, injured); another key means it is stale. The ref
  // gates the fetch (a state in the effect's deps would cancel the Fit only XI's second request), the state the render.
  const [bestXiFor, setBestXiFor] = useState<string | null>(null);
  const bestXiForRef = useRef<string | null>(null);
  // each Judge by and injured setting's XI for this scan, so switching back is instant (emptied by a new scan)
  const bestXiCache = useRef<{ scope: string; entries: Map<string, BestXiEntry> }>({
    scope: "",
    entries: new Map(),
  });

  const chooseSelected = (next: Picked) => {
    saveJson(SELECTED_KEY, next);
    setSelected(next);
  };
  const choosePanel = (next: "depth" | "options") => {
    saveJson(PANEL_KEY, next);
    setPanel(next);
  };
  const chooseStaffCategory = (next: StaffCategoryTab) => {
    saveJson(STAFF_CATEGORY_KEY, next);
    setStaffCategory(next);
  };
  const chooseBackLine = (next: BackLineFilter) => {
    saveJson(ANALYSIS_BACKLINE_KEY, next);
    setBackLine(next);
  };
  const chooseAllowAsymmetric = (next: boolean) => {
    saveJson(ANALYSIS_ASYMMETRIC_KEY, next);
    setAllowAsymmetric(next);
  };
  const chooseDepthStatus = (next: DepthStatusFilters) => {
    saveJson(DEPTH_STATUS_KEY, next);
    setDepthStatus(next);
  };

  const chooseInjured = (next: BestXiInjured) => {
    saveJson(BEST_XI_INJURED_KEY, next);
    setInjured(next);
  };
  const chooseShape = (next: BestXiShape) => {
    saveJson(BEST_XI_SHAPE_KEY, next);
    setShape(next);
  };

  useEffect(() => {
    if (!active) {
      setOpenPerson(null);
      setOpenClub(null);
    }
  }, [active]);

  useEffect(() => {
    setClub(null); // never show the last club's facts under a new scan's club
    setClubUnread(false);
  }, [dataVersion, attempt]);

  // Primary squad load runs first so it never queues behind Overview/Analysis on the backend SQLite lock.
  useEffect(() => {
    let cancelled = false;
    setSquadUpdating(true);
    // A new scan or a retry always reloads the club's facts: the reset above clears them in the same
    // commit, so the `club` this effect closed over is stale and cannot tell.
    const clubKey = `${dataVersion}-${attempt}`;
    api
      .squad(mode)
      .then(async (value) => {
        if (cancelled) return;
        let nextClub: ClubRow | null | undefined = undefined;
        let unread = false;
        if (value && (clubKeyRef.current !== clubKey || club?.uid !== value.club_uid)) {
          // Load club facts before exposing the squad so BetterOptions gets balance on first render
          // (no double-query or "no limit" flash) and ClubStrip does not shift the layout.
          nextClub = await api
            .clubProfile(value.club_uid)
            .then((p) => p?.club ?? null)
            .catch(() => null);
          unread = nextClub === null;
        }
        if (cancelled) return;
        if (value && pinnedClubUid !== null && pinnedClubUid !== value.club_uid) {
          setPinned([]);
        }
        if (value) setPinnedClubUid(value.club_uid);
        if (nextClub !== undefined) {
          clubKeyRef.current = clubKey;
          setClub(nextClub);
          setClubUnread(unread);
        }
        setLoad({ state: "ready", value });
      })
      .catch((e) => !cancelled && setLoad({ state: "error", message: message(e) }))
      .finally(() => !cancelled && setSquadUpdating(false));
    return () => {
      cancelled = true;
    };
  }, [dataVersion, attempt, mode]);

  // Secondary tab queries wait for the primary squad load so the full-screen skeleton clears as early as possible.
  const squadReady = load.state === "ready" && load.value !== null && !load.value.needs_rescan;

  // the Overview's cards and the header's league benchmark, loaded whatever the tab
  useEffect(() => {
    if (!squadReady) return;
    setOverview(null); // never show the last scan's numbers while this one loads
    setOverviewError(null);
    let cancelled = false;
    api
      .squadOverview()
      .then((v) => !cancelled && setOverview(v))
      .catch((e) => !cancelled && setOverviewError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [squadReady, dataVersion, attempt, overviewAttempt]);

  useEffect(() => {
    if (!squadReady || tab !== "players") return;
    setDevLoading(true);
    setDevError(null);
    let cancelled = false;
    api
      .squadDevelopment(devRange)
      .then((v) => {
        if (!cancelled) {
          setDevData(v);
          setDevLoading(false);
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setDevError(message(e));
          setDevLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [squadReady, tab, dataVersion, attempt, devRange, devAttempt]);

  // the Overview's Best XI: Squad Analysis's best formation with the default options (never the Analysis tab's
  // filters or pins); in Fit only also the all-players XI, so the footer can name who replaces whom. Fetched only while
  // the Overview is shown: a change made on another tab leaves it stale, and it is fetched again when the tab is back.
  const bestXiKey = `${dataVersion}|${attempt}|${bestXiAttempt}|${mode}|${injured}`;
  useEffect(() => {
    if (!squadReady || tab !== "overview" || bestXiForRef.current === bestXiKey) return;
    const cache = bestXiCache.current;
    if (cache.scope !== bestXiScope(bestXiKey)) cache.entries = new Map(); // another scan or a Try again
    cache.scope = bestXiScope(bestXiKey);
    const hit = cache.entries.get(bestXiKey);
    if (hit) {
      setBestXi({ state: "ready", xi: { ...hit }, mode });
      bestXiForRef.current = bestXiKey;
      setBestXiFor(bestXiKey);
      return;
    }
    let cancelled = false;
    // the XI on screen stays while this one loads (shownBestXi marks it updating; never another scan's)
    setBestXi((prev) => (prev.state === "ready" ? prev : { state: "loading" }));
    const ask = (exclude_injured: boolean) =>
      api.squadAnalysis({ mode, back_line: "all", allow_asymmetric: false, pinned: [], exclude_injured });
    const entry: BestXiEntry = { best: null, yours: null, otherBest: null };
    let done = false;
    ask(injured === "fit")
      .then((v) => {
        if (cancelled) return;
        done = true;
        entry.best = v?.formations[0] ?? null;
        entry.yours = v?.current_formation ?? null;
        cache.entries.set(bestXiKey, entry);
        setBestXi({ state: "ready", xi: { ...entry }, mode });
        bestXiForRef.current = bestXiKey;
        setBestXiFor(bestXiKey);
      })
      .catch((e) => {
        if (cancelled) return;
        setBestXi({ state: "error", message: message(e) });
        // the error belongs to these settings (the ref stays, so coming back to them tries again)
        setBestXiFor(bestXiKey);
      });
    if (injured === "fit") {
      ask(false)
        .then((v) => {
          if (cancelled) return;
          entry.otherBest = v?.formations[0] ?? null;
          if (done) setBestXi((prev) => (prev.state === "ready" ? { ...prev, xi: { ...entry } } : prev));
        })
        .catch(() => undefined); // without it the footer shows only the injured count
    }
    return () => {
      cancelled = true;
    };
  }, [squadReady, tab, bestXiKey]); // bestXiKey stands for dataVersion, attempt, bestXiAttempt, mode and injured

  useEffect(() => {
    if (!squadReady || !analysisVisited) return;
    let cancelled = false;
    setAnalysisUpdating(true);
    setAnalysisLoad((prev) => (prev.state === "ready" ? prev : { state: "loading" }));
    api
      .squadAnalysis({
        mode,
        back_line: backLine,
        allow_asymmetric: allowAsymmetric,
        pinned,
        exclude_injured: injured === "fit",
      })
      .then((value) => !cancelled && setAnalysisLoad({ state: "ready", value }))
      .catch((e) => !cancelled && setAnalysisLoad({ state: "error", message: message(e) }))
      .finally(() => !cancelled && setAnalysisUpdating(false));
    return () => {
      cancelled = true;
    };
  }, [squadReady, analysisVisited, dataVersion, attempt, analysisAttempt, mode, backLine, allowAsymmetric, pinned, injured]);

  useEffect(() => {
    if (!squadReady || !staffVisited) return;
    let cancelled = false;
    setStaffUpdating(true);
    setStaffLoad((prev) => (prev.state === "ready" ? prev : { state: "loading" }));
    api
      .staffSquad(mode === "pa")
      .then((value) => {
        if (cancelled) return;
        setStaffLoad({ state: "ready", value });
        if (value) {
          setStaffCaps(loadJson(`squad.staff.caps.${value.club_uid}`, {}, isCapsMap));
        }
      })
      .catch((e) => !cancelled && setStaffLoad({ state: "error", message: message(e) }))
      .finally(() => !cancelled && setStaffUpdating(false));
    return () => {
      cancelled = true;
    };
  }, [squadReady, staffVisited, dataVersion, attempt, staffAttempt, mode]);

  const chooseMode = (m: SquadViewChoice) => {
    saveJson(VIEW_KEY, m);
    setMode(m);
  };
  const chooseTab = (t: SquadTab) => {
    saveJson(TAB_KEY, t);
    if (t === "overview") setOverviewVisited(true);
    if (t === "analysis") setAnalysisVisited(true);
    if (t === "staff") setStaffVisited(true);
    setTab(t);
  };

  if (load.state === "loading") return <SquadScreenSkeleton tab={tab} />;
  if (load.state === "error") {
    return (
      <section className="card problem" role="alert">
        <h2>The squad could not be read</h2>
        <p>{load.message}</p>
        <button
          className="btn"
          onClick={() => {
            setLoad({ state: "loading" });
            setAttempt((n) => n + 1);
          }}
        >
          Try again
        </button>
      </section>
    );
  }
  const view = load.value;
  if (view === null) return <NoClubState onBrowseClubs={onBrowseClubs} />;
  if (view.needs_rescan) return <p className="empty">{NEEDS_RESCAN_TEXT}</p>;

  const pick = resolvePick(view, selected);
  const slot = pick.kind === "slot" ? (view.slots[pick.index] ?? null) : null;
  const other = pick.kind === "other" ? (view.other_positions.find((p) => p.position === pick.position) ?? null) : null;
  const thisClub = club?.uid === view.club_uid ? club : null;

  const staffView = staffLoad.state === "ready" ? staffLoad.value : null;
  const updateStaffCaps = (next: Record<string, number>) => {
    setStaffCaps(next);
    if (staffView) saveJson(`squad.staff.caps.${staffView.club_uid}`, next);
  };

  const tacticCaption = view.tactic ? view.tactic.name || "Your tactic" : null;
  const hasRoles = view.slots.some((s) => s.role != null);
  const tacticTitle = [
    tacticSourceText(view.tactic),
    hasRoles
      ? "Using your tactic's roles (hover or click a slot to see its role)."
      : "Roles are not read yet: each position uses the player's best role there.",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div className="squad-screen">
      <SquadHeader
        view={view}
        club={thisClub}
        tab={tab}
        onTab={chooseTab}
        mode={mode}
        onMode={chooseMode}
        league={overview?.league ?? null}
        staffView={staffView}
        staffCaps={staffCaps}
        onOpenPerson={(kind, uid) => setOpenPerson({ kind, uid })}
      />
      {overviewVisited && (
        <div
          id="squad-panel-overview"
          role="tabpanel"
          aria-labelledby="squad-tab-overview"
          className={tab !== "overview" ? "squad-tab-pane squad-tab-hidden" : "squad-tab-pane"}
        >
          <SquadOverview
            view={view}
            overview={overview?.club_uid === view.club_uid ? overview : null}
            overviewError={
              overviewError ??
              (overview !== null && overview.club_uid !== view.club_uid ? OVERVIEW_OTHER_CLUB_TEXT : null)
            }
            onRetryOverview={() => setOverviewAttempt((n) => n + 1)}
            bestXi={shownBestXi(bestXi, bestXiFor, bestXiKey)}
            onRetryBestXi={() => {
              setBestXi({ state: "loading" });
              setBestXiAttempt((n) => n + 1);
            }}
            injured={injured}
            onInjured={chooseInjured}
            shape={shape}
            onShape={chooseShape}
            mode={mode}
            balance={thisClub?.balance ?? null}
            onOpen={(uid) => setOpenPerson({ kind: "player", uid })}
            onAnalysis={() => chooseTab("analysis")}
          />
        </div>
      )}
      <div className="squad-tray-wrap">
        <CompareTrayBar />
      </div>
      {analysisVisited && (
        <div
          id="squad-panel-analysis"
          role="tabpanel"
          aria-labelledby="squad-tab-analysis"
          className={tab !== "analysis" ? "squad-tab-pane squad-tab-hidden" : "squad-tab-pane"}
        >
          {analysisLoad.state === "loading" ? (
            <SquadAnalysisSkeleton />
          ) : analysisLoad.state === "error" ? (
            <section className="card problem" role="alert">
              <h2>Squad analysis could not be loaded</h2>
              <p>{analysisLoad.message}</p>
              <button
                type="button"
                className="btn"
                onClick={() => {
                  setAnalysisLoad({ state: "loading" });
                  setAnalysisAttempt((n) => n + 1);
                }}
              >
                Try again
              </button>
            </section>
          ) : analysisLoad.value === null ? (
            <NoClubState onBrowseClubs={onBrowseClubs} />
          ) : (
            <SquadAnalysis
              view={analysisLoad.value}
              injured={injured}
              onInjured={chooseInjured}
              backLine={backLine}
              onBackLine={chooseBackLine}
              allowAsymmetric={allowAsymmetric}
              onAllowAsymmetric={chooseAllowAsymmetric}
              pinned={pinned}
              onPinned={setPinned}
              onOpen={(uid) => setOpenPerson({ kind: "player", uid })}
              updating={analysisUpdating}
            />
          )}
        </div>
      )}
      {staffVisited && (
        <div
          id="squad-panel-staff"
          role="tabpanel"
          aria-labelledby="squad-tab-staff"
          className={tab !== "staff" ? "squad-tab-pane squad-tab-hidden" : "squad-tab-pane"}
        >
          {staffLoad.state === "loading" ? (
            <StaffSquadSkeleton />
          ) : staffLoad.state === "error" ? (
            <section className="card problem" role="alert">
              <h2>Backroom staff could not be loaded</h2>
              <p>{staffLoad.message}</p>
              <button
                type="button"
                className="btn"
                onClick={() => {
                  setStaffLoad({ state: "loading" });
                  setStaffAttempt((n) => n + 1);
                }}
              >
                Try again
              </button>
            </section>
          ) : staffLoad.value === null ? (
            <NoClubState onBrowseClubs={onBrowseClubs} />
          ) : (
            <StaffSquad
              key={staffLoad.value.club_uid}
              view={staffLoad.value}
              club={thisClub}
              category={staffCategory}
              onCategory={chooseStaffCategory}
              caps={staffCaps}
              onCapsChange={updateStaffCaps}
              onOpen={(uid) => setOpenPerson({ kind: "staff", uid })}
              updating={staffUpdating}
            />
          )}
        </div>
      )}
      <div
        id="squad-panel-players"
        role="tabpanel"
        aria-labelledby="squad-tab-players"
        className={tab !== "players" ? "squad-tab-hidden" : undefined}
      >
      {slot === null && other === null ? (
        <div className="squad-side squad-side-alone">
          <section className="card squad-notactic" role="note">
            <h3>Your tactic is not available</h3>
            <p className="muted">{view.tactic_note ?? NO_TACTIC_TEXT}</p>
            <p className="squad-notactic-action">
              <button type="button" className="link-button" onClick={() => chooseTab("analysis")}>
                View best formations in Analysis →
              </button>
            </p>
          </section>
        </div>
      ) : (
        <div className="squad-body squad-body-wide squad-tab-pane">
          <div className="data-updating-target" data-updating={squadUpdating ? "true" : undefined}>
          <SquadPitch
            slots={view.slots}
            others={view.other_positions}
            selected={slot?.index ?? null}
            selectedOther={other?.position ?? null}
            caption={tacticCaption}
            captionTitle={tacticTitle}
            note={noXiPicked(view) ? NO_XI_TEXT : null}
            selection={view.selection}
            onSelect={(i) => chooseSelected({ index: i, position: view.slots[i].position, other: false })}
            onSelectOther={(position) => chooseSelected({ index: 0, position, other: true })}
          />
          </div>
          <SidePanels
            key={other ? `o-${other.position}` : `s-${slot?.index}`}
            view={view}
            club={thisClub}
            clubUnread={clubUnread}
            slot={slot}
            other={other}
            panel={panel}
            onPanel={choosePanel}
            depthStatus={depthStatus}
            onDepthStatus={chooseDepthStatus}
            updating={squadUpdating}
            onOpen={(uid) => {
              setOpenClub(null);
              setOpenPerson({ kind: "player", uid });
            }}
            onOpenClub={(uid) => {
              setOpenPerson(null);
              setOpenClub(uid);
            }}
          />
        </div>
      )}
      {tab === "players" && (
        <SquadDevelopment
          data={devData}
          loading={devLoading}
          error={devError}
          range={devRange}
          onRange={setDevRange}
          onRetry={() => setDevAttempt((n) => n + 1)}
          onOpen={(uid) => {
            setOpenClub(null);
            setOpenPerson({ kind: "player", uid });
          }}
        />
      )}
      </div>
      {openPerson !== null && (
        <Drawer
          title={openPerson.kind === "staff" ? "Staff profile" : "Player profile"}
          onClose={() => setOpenPerson(null)}
        >
          <OpenPerson person={openPerson} />
        </Drawer>
      )}
      {openClub !== null && (
        <Drawer title="Club profile" onClose={() => setOpenClub(null)}>
          <OpenPlace place={{ kind: "club", uid: openClub }} />
        </Drawer>
      )}
    </div>
  );
}

/** Multi-select team & status filter pills for Squad Depth. */
function DepthFilters({
  depth,
  selectedTeams,
  onTeams,
  status,
  onStatus,
}: {
  depth: DepthEntry[];
  selectedTeams: string[];
  onTeams: (next: string[]) => void;
  status: DepthStatusFilters;
  onStatus: (next: DepthStatusFilters) => void;
}) {
  if (depth.length === 0) return null;
  const groups = depthTeamGroups(depth);
  const away = awayCount(depth);
  const atHome = depth.length - away;
  const active = selectedTeams.filter((lbl) => groups.some((g) => g.label === lbl));
  return (
    <>
      {groups.length >= 2 && (
        <div className="squad-options-roles" role="group" aria-label="Filter squad depth by team">
          <div className="squad-toggles">
            <button
              type="button"
              className="squad-toggle"
              aria-pressed={active.length === 0}
              onClick={() => onTeams([])}
            >
              All ({atHome})
            </button>
            {groups.map((g) => (
              <button
                key={g.label}
                type="button"
                className="squad-toggle"
                aria-pressed={active.includes(g.label)}
                onClick={() => onTeams(toggleDepthTeam(active, g.label))}
              >
                {g.label} ({g.count})
              </button>
            ))}
          </div>
        </div>
      )}
      <div className="squad-options-bar squad-filter-bar">
        <div className="squad-toggles" role="group" aria-label="Filter squad depth by status">
          <button
            type="button"
            className="squad-toggle"
            aria-pressed={status.contract_ending}
            title="The contract ends within the chosen window"
            onClick={() => onStatus({ ...status, contract_ending: !status.contract_ending })}
          >
            Contract ending
          </button>
          {status.contract_ending && (
            <span className="squad-contract-win" role="radiogroup" aria-label="Contract ending within">
              {CONTRACT_WINDOWS.map((w) => (
                <button
                  key={w.months}
                  type="button"
                  role="radio"
                  aria-checked={status.contract_ending_months === w.months}
                  onClick={() => onStatus({ ...status, contract_ending_months: w.months })}
                >
                  {w.label}
                </button>
              ))}
            </span>
          )}
          <button
            type="button"
            className="squad-toggle"
            aria-pressed={status.transfer_listed}
            title="Listed for transfer"
            onClick={() => onStatus({ ...status, transfer_listed: !status.transfer_listed })}
          >
            Transfer listed
          </button>
          <button
            type="button"
            className="squad-toggle"
            aria-pressed={status.loan_listed}
            title="Listed for loan"
            onClick={() => onStatus({ ...status, loan_listed: !status.loan_listed })}
          >
            Loan listed
          </button>
          {away > 0 && (
            <button
              type="button"
              className="squad-toggle"
              aria-pressed={status.on_loan}
              title="Also list your players who are out on loan at other clubs. They are never counted as cover."
              onClick={() => onStatus({ ...status, on_loan: !status.on_loan })}
            >
              On loan ({away})
            </button>
          )}
        </div>
      </div>
    </>
  );
}

function DepthTableHead({
  abilityLabel,
  order,
  orderDesc,
  onOrder,
}: {
  abilityLabel: string;
  order: DepthOrder;
  orderDesc: boolean;
  onOrder: (next: DepthOrder) => void;
}) {
  const sortTh = (col: DepthOrder, label: string, cls: string) => (
    <th className={cls} aria-sort={order === col ? (orderDesc ? "descending" : "ascending") : "none"}>
      <button
        type="button"
        className={order === col ? "squad-sort-btn on" : "squad-sort-btn"}
        title={`Sort by ${label.toLowerCase()} (click again to reverse)`}
        onClick={() => onOrder(col)}
      >
        {label}
        {order === col ? (orderDesc ? " ↓" : " ↑") : ""}
      </button>
    </th>
  );
  return (
    <thead>
      <tr>
        <th>Player</th>
        {sortTh("age", "Age", "num")}
        {sortTh("value", "Value", "num")}
        {sortTh("wage", "Wage", "num")}
        {sortTh("contract", "Contract", "squad-contract")}
        {sortTh("ability", abilityLabel, "num")}
        {sortTh("score", "Role Rating", "num")}
      </tr>
    </thead>
  );
}

/** The club's players at a position, ranked; nobody starts here (a position the tactic does not use, or one role picked). */
function RankPanel({
  position,
  note,
  depth,
  slots,
  atPa,
  mode,
  gameDate,
  status,
  onStatus,
  order,
  orderDesc,
  onOrder,
  rolePicker,
  onOpen,
  updating = false,
}: {
  position: string;
  note: string;
  depth: DepthEntry[];
  slots: SlotPick[];
  atPa: boolean;
  mode: SquadMode;
  gameDate?: string;
  status: DepthStatusFilters;
  onStatus: (next: DepthStatusFilters) => void;
  order: DepthOrder;
  orderDesc: boolean;
  onOrder: (next: DepthOrder) => void;
  rolePicker?: React.ReactNode;
  onOpen: (uid: number) => void;
  updating?: boolean;
}) {
  const { money } = useApp();
  const [teams, setTeams] = useState<string[]>([]);
  const rows = sortDepth(filterDepth(depth, teams, status, gameDate), order, orderDesc);
  const abilityLabel = mode === "forecast" ? "3Y" : atPa ? "PA" : "CA";
  const depthRefresh = useRefreshPulse(
    [
      mode,
      teams.join("|"),
      status.contract_ending,
      status.contract_ending_months,
      status.transfer_listed,
      status.loan_listed,
      status.on_loan,
      order,
      orderDesc,
      depth,
      money.currency,
      money.period,
    ],
    !updating,
  );
  return (
    <section
      className="card squad-depth"
      aria-label={`Squad at ${position}`}
      data-card-refresh={depthRefresh}
    >
      <div className="squad-depth-head">
        <h3>
          Squad Depth <span className="muted">· {position} · {note}</span>
        </h3>
        {rolePicker}
      </div>
      <DepthFilters depth={depth} selectedTeams={teams} onTeams={setTeams} status={status} onStatus={onStatus} />
      {depth.length === 0 ? (
        <p className="muted">{slotEmptyText()}</p>
      ) : rows.length === 0 ? (
        <p className="muted data-updating-target" data-refresh={depthRefresh} data-updating={updating ? "true" : undefined}>
          No squad players match these filters.
        </p>
      ) : (
        <div className="squad-table-scroll data-updating-target" data-updating={updating ? "true" : undefined}>
        <table className="squad-table">
          <DepthTableHead abilityLabel={abilityLabel} order={order} orderDesc={orderDesc} onOrder={onOrder} />
          <tbody data-refresh={depthRefresh}>
            {rows.map((e) => (
              <tr key={e.uid} data-dim={!e.first_team || isAway(e) || e.injury === "injured"}>
                <td className="squad-who">
                  <div className="squad-who-in">
                    <CompareButton uid={e.uid} name={e.name} kind="player" />
                    <Star uid={e.uid} name={e.name} />
                    <ListPhoto uid={e.uid} name={e.name} />
                    <ListBadge kind="nation" uid={e.nation_uid} />
                    <button type="button" className="link-button" onClick={() => onOpen(e.uid)}>
                      {e.name}
                    </button>
                    {e.starts_at !== null && slots[e.starts_at] && (
                      <span className="squad-tag starts" title="In your XI, at another position">
                        My XI ({slots[e.starts_at].position})
                      </span>
                    )}
                    {loanedInText(e) && (
                      <span className="squad-tag loan-in" title={loanedInTitle(e)}>
                        {loanedInText(e)}
                      </span>
                    )}
                    <InjuryTag facts={e} />
                    {isAway(e) ? (
                      <span className="squad-tag away" title={awayTitle(e)}>
                        {awayText(e)}
                      </span>
                    ) : (
                      !e.first_team && (
                        <span className="squad-tag" title={depthEntryTeamLabel(e)}>
                          {depthEntryTeamLabel(e)}
                        </span>
                      )
                    )}
                  </div>
                </td>
                <td className="num squad-age">{e.age ?? ""}</td>
                <td className="num squad-age"><PlayerValue value={e.value} estimate={e.value_estimate} ca={e.ability} /></td>
                <td className="num squad-age">{e.wage == null ? "" : formatWage(e.wage, money)}</td>
                <td className="squad-contract">{e.contract_expires ? formatMonthYear(e.contract_expires) : ""}</td>
                <td className={`num rated ${abilityBand(e.ability)}`}>{e.ability}</td>
                <td className={`num rated ${ratingBand(e.score)}`}>{formatScore(e.score)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
      )}
    </section>
  );
}

/**
 * The side panels for the picked position: Depth (with role picker) and Transfer targets side-by-side on wide screens,
 * and tabbed on narrower screens.
 */
function SidePanels({
  view,
  club,
  clubUnread = false,
  slot,
  other,
  panel,
  onPanel,
  depthStatus,
  onDepthStatus,
  updating = false,
  onOpen,
  onOpenClub,
}: {
  view: SquadView;
  club: ClubRow | null;
  /** The club's facts could not be read, so Realistic has no budget to start from. */
  clubUnread?: boolean;
  slot: SlotPick | null;
  other: OtherPosition | null;
  panel: "depth" | "options";
  onPanel: (p: "depth" | "options") => void;
  depthStatus: DepthStatusFilters;
  onDepthStatus: (next: DepthStatusFilters) => void;
  updating?: boolean;
  onOpen: (uid: number) => void;
  onOpenClub: (uid: number) => void;
}) {
  const { dataVersion } = useApp();
  const position = other ? other.position : (slot?.position ?? "");
  const [role, setRole] = useState<string | null>(null);
  const [roles, setRoles] = useState<string[]>([]);
  const [rolesError, setRolesError] = useState<string | null>(null);
  const [depthOrder, setDepthOrder] = useState<DepthOrder>(() => loadJson(DEPTH_ORDER_KEY, "score", isDepthOrder));
  const [depthOrderDesc, setDepthOrderDesc] = useState<boolean>(() =>
    loadJson(DEPTH_ORDER_DESC_KEY, defaultDepthDesc(loadJson(DEPTH_ORDER_KEY, "score", isDepthOrder)), isBool),
  );
  const chooseDepthOrder = (next: DepthOrder) => {
    const nextDesc = depthOrder === next ? !depthOrderDesc : defaultDepthDesc(next);
    saveJson(DEPTH_ORDER_KEY, next);
    saveJson(DEPTH_ORDER_DESC_KEY, nextDesc);
    setDepthOrder(next);
    setDepthOrderDesc(nextDesc);
  };
  // the rows of the picked role, with what they were read for: a result for another role, view or scan is not shown;
  // `error` when they could not be read (never shown as an empty squad, which would drop the bar to beat)
  const [chosen, setChosen] = useState<{ role: string; mode: SquadMode; version: number; rows: DepthEntry[]; error?: string } | null>(null);

  useEffect(() => {
    let cancelled = false;
    setRolesError(null);
    api
      .rolesAt(position)
      .then((r) => !cancelled && setRoles(r))
      .catch((e) => {
        if (cancelled) return;
        setRoles([]);
        setRolesError(message(e));
      });
    return () => {
      cancelled = true;
    };
  }, [position, dataVersion]);

  useEffect(() => {
    setChosen(null);
    if (role === null) return;
    let cancelled = false;
    api
      .squadRole(position, role, view.mode)
      .then((rows) => !cancelled && setChosen({ role, mode: view.mode, version: dataVersion, rows }))
      .catch((e) => !cancelled && setChosen({ role, mode: view.mode, version: dataVersion, rows: [], error: message(e) }));
    return () => {
      cancelled = true;
    };
  }, [position, role, view.mode, dataVersion]);

  const ready = role !== null && chosen?.role === role && chosen.mode === view.mode && chosen.version === dataVersion ? chosen : null;
  const roleFailed = ready?.error ?? null;
  const target =
    role !== null ? (ready && !roleFailed ? roleTarget(position, role, ready.rows) : null) : other ? otherTarget(other) : slot ? slotTarget(slot) : null;

  const rolePicker = (
    <div className="squad-role-pick">
      <span className="muted">Role</span>
      <Dropdown
        label="Role to score in"
        value={role ?? ""}
        options={[
          { value: "", label: slot?.role ? `Tactic: ${slot.role}` : other || !slot?.starter ? "Best role" : "Starter's role" },
          ...roles.map((r) => ({ value: r, label: r })),
        ]}
        onChange={(v) => setRole(v === "" ? null : v)}
        width="265px"
        showLabel={false}
      />
      {rolesError && (
        <span className="field-error squad-role-error" role="alert" title={rolesError}>
          Couldn't read the roles at {position}
        </span>
      )}
    </div>
  );

  return (
    <div className="squad-panels-grid" data-active-panel={panel}>
      <div className="squad-panel-bar squad-panel-bar-narrow">
        <div className="squad-switch squad-panel-tabs" role="tablist" aria-label="Panel" onKeyDown={segmentKeyDown}>
          <button type="button" role="tab" aria-selected={panel === "depth"} onClick={() => onPanel("depth")}>
            {other || role !== null ? "Squad" : "Depth"}
          </button>
          <button type="button" role="tab" aria-selected={panel === "options"} onClick={() => onPanel("options")}>
            Transfer targets
          </button>
        </div>
      </div>
      <div className="squad-col-depth">
        {role !== null ? (
          roleFailed ? (
            <section className="card squad-depth" aria-label={`Squad at ${position}`}>
              <div className="squad-depth-head">
                <h3>
                  Squad Depth <span className="muted">· {position} · as {role}</span>
                </h3>
                {rolePicker}
              </div>
              <p className="field-error" role="alert">
                Couldn't score your squad as {role}: {roleFailed}
              </p>
            </section>
          ) : ready ? (
            <RankPanel position={position} note={`as ${role}`} depth={ready.rows} slots={view.slots} atPa={view.at_pa} mode={view.mode} gameDate={view.game_date} status={depthStatus} onStatus={onDepthStatus} order={depthOrder} orderDesc={depthOrderDesc} onOrder={chooseDepthOrder} rolePicker={rolePicker} onOpen={onOpen} updating={updating} />
          ) : (
            <p className="muted" aria-live="polite">Looking…</p>
          )
        ) : other ? (
          <RankPanel position={other.position} note="not in your formation" depth={other.depth} slots={view.slots} atPa={view.at_pa} mode={view.mode} gameDate={view.game_date} status={depthStatus} onStatus={onDepthStatus} order={depthOrder} orderDesc={depthOrderDesc} onOrder={chooseDepthOrder} rolePicker={rolePicker} onOpen={onOpen} updating={updating} />
        ) : (
          slot && <DepthPanel key={slot.index} slot={slot} atPa={view.at_pa} mode={view.mode} gameDate={view.game_date} status={depthStatus} onStatus={onDepthStatus} order={depthOrder} orderDesc={depthOrderDesc} onOrder={chooseDepthOrder} rolePicker={rolePicker} onOpen={onOpen} updating={updating} />
        )}
      </div>
      <div className="squad-col-options">
        {target ? (
          <BetterOptions key={`${view.club_uid}-${position}-${role ?? "auto"}-${dataVersion}`} target={target} roles={roles} view={view} club={club} clubUnread={clubUnread} onOpen={onOpen} onOpenClub={onOpenClub} />
        ) : roleFailed ? (
          <section className="card squad-depth squad-options" aria-label={`Transfer targets at ${position}`}>
            <div className="squad-depth-head">
              <h3>
                Transfer Targets <span className="muted">· {position}</span>
              </h3>
            </div>
            <p className="muted">
              None shown: they are judged against your squad as {role}, which could not be read. Pick another role to try again.
            </p>
          </section>
        ) : (
          <p className="muted" aria-live="polite">Looking…</p>
        )}
      </div>
    </div>
  );
}

function DepthPanel({
  slot,
  atPa,
  mode,
  gameDate,
  status,
  onStatus,
  order,
  orderDesc,
  onOrder,
  rolePicker,
  onOpen,
  updating = false,
}: {
  slot: SlotPick;
  atPa: boolean;
  mode: SquadMode;
  gameDate?: string;
  status: DepthStatusFilters;
  onStatus: (next: DepthStatusFilters) => void;
  order: DepthOrder;
  orderDesc: boolean;
  onOrder: (next: DepthOrder) => void;
  rolePicker?: React.ReactNode;
  onOpen: (uid: number) => void;
  updating?: boolean;
}) {
  const { money } = useApp();
  const [teams, setTeams] = useState<string[]>([]);
  const rows = sortDepth(filterDepth(slot.depth, teams, status, gameDate), order, orderDesc);
  const abilityLabel = mode === "forecast" ? "3Y" : atPa ? "PA" : "CA";
  const coverTone = slot.cover === "Covered" ? "covered" : slot.cover === "Thin" ? "thin" : "missing";
  const coverText = slot.cover === "Covered" ? "Covered" : slot.cover === "Thin" ? "Thin" : "No depth";
  const depthRefresh = useRefreshPulse(
    [
      mode,
      teams.join("|"),
      status.contract_ending,
      status.contract_ending_months,
      status.transfer_listed,
      status.loan_listed,
      status.on_loan,
      order,
      orderDesc,
      slot.depth,
      money.currency,
      money.period,
    ],
    !updating,
  );
  return (
    <section
      className="card squad-depth"
      aria-label={`Depth at ${slot.position}`}
      data-card-refresh={depthRefresh}
    >
      <div className="squad-depth-head">
        <div className="squad-depth-title-row">
          <h3>
            Squad Depth <span className="muted">· {slot.position}</span>
          </h3>
          <span className={`staff-badge staff-badge-${coverTone}`} title={coverLabel(slot.cover, slot.needed)}>
            {coverText}
          </span>
          {slot.future_cover && (
            <span className="staff-badge squad-badge-future" title="Youth or B-team prospect covers this slot">
              Future cover
            </span>
          )}
        </div>
        {rolePicker}
      </div>
      <DepthFilters depth={slot.depth} selectedTeams={teams} onTeams={setTeams} status={status} onStatus={onStatus} />
      {slot.depth.length === 0 ? (
        <p className="muted">{slotEmptyText()}</p>
      ) : rows.length === 0 ? (
        <p className="muted data-updating-target" data-refresh={depthRefresh} data-updating={updating ? "true" : undefined}>
          No squad players match these filters.
        </p>
      ) : (
        <div className="squad-table-scroll data-updating-target" data-updating={updating ? "true" : undefined}>
        <table className="squad-table">
          <DepthTableHead abilityLabel={abilityLabel} order={order} orderDesc={orderDesc} onOrder={onOrder} />
          <tbody data-refresh={depthRefresh}>
            {rows.map((e) => (
              <tr key={e.uid} data-starter={e.starter} data-dim={!e.first_team || isAway(e) || e.injury === "injured"}>
                <td className="squad-who">
                  <div className="squad-who-in">
                    <CompareButton uid={e.uid} name={e.name} kind="player" />
                    <Star uid={e.uid} name={e.name} />
                    <ListPhoto uid={e.uid} name={e.name} />
                    <ListBadge kind="nation" uid={e.nation_uid} />
                    <button type="button" className="link-button" onClick={() => onOpen(e.uid)}>
                      {e.name}
                    </button>
                    {e.starter && <span className="squad-tag starts">My XI</span>}
                    <InjuryTag facts={e} />
                    {isAway(e) && (
                      <span className="squad-tag away" title={awayTitle(e)}>
                        {awayText(e)}
                      </span>
                    )}
                    {loanedInText(e) && (
                      <span className="squad-tag loan-in" title={loanedInTitle(e)}>
                        {loanedInText(e)}
                      </span>
                    )}
                    {!e.first_team && !isAway(e) && (
                      <span
                        className="squad-tag"
                        title={
                          e.starter
                            ? `In your XI, but is in ${depthEntryTeamLabel(e)}`
                            : depthEntryTeamLabel(e)
                        }
                      >
                        {depthEntryTeamLabel(e)}
                      </span>
                    )}
                  </div>
                </td>
                <td className="num squad-age">{e.age ?? ""}</td>
                <td className="num squad-age"><PlayerValue value={e.value} estimate={e.value_estimate} ca={e.ability} /></td>
                <td className="num squad-age">{e.wage == null ? "" : formatWage(e.wage, money)}</td>
                <td className="squad-contract">{e.contract_expires ? formatMonthYear(e.contract_expires) : ""}</td>
                <td className={`num rated ${abilityBand(e.ability)}`}>{e.ability}</td>
                <td className={`num rated ${ratingBand(e.score)}`}>{formatScore(e.score)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
      )}
    </section>
  );
}
