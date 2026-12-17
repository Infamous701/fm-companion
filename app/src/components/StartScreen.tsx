import { useEffect, useRef, useState } from "react";
import type { AppSummary } from "../bindings";
import icon from "../assets/fmc-icon.png";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";
import { describeStartup, GAME_FOUND_TEXT, GAME_WATCH_MS, greeting, welcomeGame } from "../lib/startup";
import { loadJson, saveJson } from "../lib/persist";
import { markSeen, tipOrder, TIPS, tipText } from "../lib/tips";
import { useFocusTrap } from "../lib/useFocusTrap";
import { Badge } from "./Badge";
import { CheckIcon, CloseIcon, PageNextIcon, PagePrevIcon } from "./Icons";
import { PitchArt } from "./PitchArt";

/** How long it takes to fade out before expanding into the main window (matches the CSS). */
const FADE_MS = 180;
/** How long the compact startup window stays up once DB and settings are ready (scan continues in the background). */
const HOLD_SECONDS = 5;
/** If the app is still not ready after this long, a button lets the user in anyway (something is stuck). */
const STUCK_MS = 12000;

/**
 * Covers the app while it opens: the name, and the steps it is waiting for (the database, the settings, the
 * game). The screens load behind it, and it fades out automatically once everything is ready. On a first run,
 * with no game data yet, it turns into a welcome that says what to do, and waits for a scan or for "Continue".
 */
export function StartScreen({ onFinished }: { onFinished: () => void }) {
  const { t } = useTranslation();
  const { settingsLoaded, scan, dataVersion, rescan } = useApp();
  const [summary, setSummary] = useState<AppSummary | null>(null);
  const [failed, setFailed] = useState(false);
  const [skipped, setSkipped] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const cardRef = useRef<HTMLDivElement>(null);
  useFocusTrap(cardRef, "modal", !leaving);
  const [stuck, setStuck] = useState(false);
  const [forced, setForced] = useState(false);
  const [holdDone, setHoldDone] = useState(false);
  // the tips in the order to show them (unseen first, newest first), worked out once per start; the arrows step
  // through them all
  const [tips] = useState(() =>
    tipOrder(TIPS, new Set(loadJson<string[]>("tips.seen", [], (v): v is string[] => Array.isArray(v) && v.every((x) => typeof x === "string"))), Math.random),
  );
  const [tipAt, setTipAt] = useState(0);
  const tip = tips[tipAt];
  // a tip on screen counts as seen (kept on this computer)
  useEffect(() => {
    if (!tip) return;
    const seen = loadJson<string[]>("tips.seen", [], (v): v is string[] => Array.isArray(v) && v.every((x) => typeof x === "string"));
    saveJson("tips.seen", markSeen(seen, tip.id));
  }, [tip]);
  const stepTip = (delta: 1 | -1) => setTipAt((i) => (i + delta + tips.length) % tips.length);
  const finished = useRef(onFinished);
  finished.current = onFinished;

  useEffect(() => {
    const s = window.setTimeout(() => setStuck(true), STUCK_MS);
    return () => window.clearTimeout(s);
  }, []);
  // (again after a scan, so a first scan that fills the database ends the welcome)
  useEffect(() => {
    let cancelled = false;
    api
      .summary()
      .then((s) => !cancelled && (setSummary(s), setFailed(false)))
      .catch(() => !cancelled && setFailed(true));
    return () => {
      cancelled = true;
    };
  }, [dataVersion]);

  const view = describeStartup({ settingsLoaded, summary, summaryFailed: failed, scan });
  const welcome = view.ready && view.empty && !skipped;
  // Once DB and settings are ready (returning user), hold the compact window for 5 seconds with a progress fill on the
  // Kickoff button (any FM scan keeps running in the background). Clicking Kickoff or pressing Enter opens immediately.
  const holding = view.ready && !welcome && !forced && !skipped;

  useEffect(() => {
    if (!holding) return;
    const t = window.setTimeout(() => setHoldDone(true), HOLD_SECONDS * 1000);
    return () => window.clearTimeout(t);
  }, [holding]);

  const go = forced || skipped || (holding && holdDone);

  useEffect(() => {
    if (!go) return;
    setLeaving(true);
    const t = window.setTimeout(() => finished.current(), FADE_MS);
    return () => window.clearTimeout(t);
  }, [go]);

  // Left/right arrows step tips; Enter jumps straight into the app during the 5s hold or skips the first-run welcome.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey || ["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
      if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        e.preventDefault();
        stepTip(e.key === "ArrowLeft" ? -1 : 1);
        return;
      }
      if (holding && e.key === "Enter") {
        const t = e.target as HTMLElement | null;
        if (!t?.closest("button, a, input, textarea, select")) {
          e.preventDefault();
          setForced(true);
        }
        return;
      }
      if (!welcome) return;
      if (e.key === "Escape") {
        e.preventDefault();
        skip();
      } else if (e.key === "Enter") {
        const t = e.target as HTMLElement | null;
        if (!t?.closest("button, a, input, textarea, select")) {
          e.preventDefault();
          skip();
        }
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [welcome, holding]);
  /** Carry on from the first-run welcome without any data. */
  function skip() {
    setSkipped(true);
  }
  const hello = greeting(summary);
  const clubUid = summary?.summary.latest_scan?.my_club_uid ?? null;
  const clubName = summary?.summary.latest_scan?.my_club ?? null;

  const scanView = describeScan(scan, { hasData: !welcome });
  const scanning = scan?.running === true;
  // On the first-run welcome, while the game is not running, look for it every few seconds (the process list only).
  const [gameUp, setGameUp] = useState<boolean | null>(null);
  const game = welcomeGame({ lastKind: scan?.last?.kind, running: gameUp, scanning });
  useEffect(() => {
    if (!welcome || !game.watch) return;
    let cancelled = false;
    const look = () =>
      api
        .gameRunning()
        .then((up) => !cancelled && setGameUp(up))
        .catch(() => {});
    const t = window.setInterval(look, GAME_WATCH_MS);
    return () => {
      cancelled = true;
      window.clearInterval(t);
    };
  }, [welcome, game.watch]);
  // a new scan result starts the watch afresh
  useEffect(() => setGameUp(null), [scan?.last]);

  return (
    <div
      className={leaving ? "start leaving" : "start"}
      data-tauri-drag-region
      role={welcome ? "dialog" : "status"}
      aria-modal={welcome || undefined}
      aria-live={welcome ? undefined : "polite"}
      aria-label={welcome ? t("startScreen.welcomeAria") : t("startScreen.startingAria")}
    >
      <PitchArt />
      {clubUid !== null && (
        <div className="start-club-watermark" aria-hidden="true">
          <Badge kind="club" uid={clubUid} name={clubName} />
        </div>
      )}
      <button
        type="button"
        className="btn quiet icon start-close"
        onClick={() => void api.closeSplash().catch(() => {})}
        aria-label={t("startScreen.closeAria")}
        title={t("common.close")}
      >
        <CloseIcon />
      </button>

      <div className="start-body" ref={cardRef} data-tauri-drag-region>
        {/* Left hero column: emblem, title, and manager/save identity */}
        <div className="start-hero" data-tauri-drag-region>
          <div className="start-brand" data-tauri-drag-region>
            <img className="start-mark" src={icon} alt="" width={54} height={54} />
            <div className="start-name">
              FM <span>Companion</span>
            </div>
          </div>

          {!welcome ? (
            hello ? (
              <div className="start-hello" data-tauri-drag-region>
                <p className="start-greeting">{hello.title}</p>
                {hello.detail && (
                  <p className="start-detail">
                    {clubUid !== null && <Badge kind="club" uid={clubUid} name={clubName} className="pic-inline" />}
                    <span>{hello.detail}</span>
                  </p>
                )}
              </div>
            ) : (
              <p className="start-tag" data-tauri-drag-region>
                {t("startScreen.tagline")}
              </p>
            )
          ) : (
            <div className="start-hello" data-tauri-drag-region>
              <p className="start-greeting">{t("startScreen.welcome")}</p>
              <p className="start-detail">{t("startScreen.noDataYet")}</p>
            </div>
          )}
        </div>

        {/* Right glass panel: startup checklist & countdown, or first-run welcome steps */}
        <div className="start-panel">
          {!welcome ? (
            <>
              <ul className="start-steps">
                {view.steps.map((s) => (
                  <li key={s.label} className={s.failed ? "problem" : s.done ? "done" : undefined}>
                    <span className="start-dot" aria-hidden="true">
                      {s.done && !s.failed && <CheckIcon />}
                    </span>
                    {s.label}
                  </li>
                ))}
              </ul>
              <div className="start-ready-row">
                <span className="start-scan muted">{view.scanLine ?? ""}</span>
                <button
                  type="button"
                  className={holding ? "btn start-go counting" : "btn start-go"}
                  style={holding ? ({ ["--hold-s" as string]: `${HOLD_SECONDS}s` } as React.CSSProperties) : undefined}
                  disabled={!view.ready}
                  onClick={() => setForced(true)}
                >
                  <span className="start-go-label">
                    {view.ready ? (
                      <>
                        {t("startScreen.kickoff")} <span className="kbd">↵</span>
                      </>
                    ) : (
                      t("common.loading")
                    )}
                  </span>
                </button>
              </div>
              {!view.ready && stuck && (
                <div className="start-stuck">
                  <p className="muted">{t("startScreen.stuck")}</p>
                  <button className="btn" onClick={() => setForced(true)}>
                    {t("startScreen.continueAnyway")}
                  </button>
                </div>
              )}
            </>
          ) : (
            <div className="start-welcome">
              <p className="start-welcome-lead">{t("startScreen.toGetStarted")}</p>
              <ol>
                <li>{t("startScreen.step1")}</li>
                <li>{t("startScreen.step2")}</li>
              </ol>
              {game.found ? (
                <p className="start-status ok">{GAME_FOUND_TEXT}</p>
              ) : (
                scanView && (
                  <p className={`start-status ${scanView.tone}`}>
                    {scanView.text}
                    {scanView.detail ? <span className="muted"> · {scanView.detail}</span> : null}
                  </p>
                )
              )}
              {scanView?.progress !== undefined && <progress value={scanView.progress} max={1} aria-label={t("nav.scanProgress")} />}
              <div className="start-actions">
                {/* the scan could not tell whose save it is: one button per manager in place of Update */}
                {!scanning && scanView?.managers && scanView.managers.length > 0 ? (
                  scanView.managers.map((name) => (
                    <button key={name} className="btn primary" onClick={() => void api.scanAsManager(name)}>
                      {t("banners.manager.imManager", { name })}
                    </button>
                  ))
                ) : (
                  /* Update leads, except while the game is not running: then it could not read anything yet */
                  <button className={game.lead === "update" ? "btn primary" : "btn quiet"} onClick={rescan} disabled={scanning}>
                    {t("nav.updateFromGame")}
                  </button>
                )}
                <button className={game.lead === "continue" ? "btn primary" : "btn quiet"} onClick={skip}>
                  {t("startScreen.continueWithoutData")}
                </button>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Bottom broadcast-style tip bar */}
      {tip && (
        <div className="start-foot">
          <button
            className="btn quiet icon start-tip-step"
            onClick={() => stepTip(-1)}
            aria-label={t("startScreen.prevTipAria")}
            title={t("startScreen.prevTipTitle")}
          >
            <PagePrevIcon />
          </button>
          <p className="start-tip" aria-live="polite">
            <span>{t("startScreen.tipLabel")}</span> {tipText(tip)}
          </p>
          <span className="start-tip-count muted">
            {tipAt + 1}/{tips.length}
          </span>
          <button
            className="btn quiet icon start-tip-step"
            onClick={() => stepTip(1)}
            aria-label={t("startScreen.nextTipAria")}
            title={t("startScreen.nextTipTitle")}
          >
            <PageNextIcon />
          </button>
        </div>
      )}

      {/* Countdown bar paused while reviewing */}
    </div>
  );
}
