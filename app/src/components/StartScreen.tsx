import { useEffect, useRef, useState } from "react";
import type { AppSummary } from "../bindings";
import icon from "../assets/fmc-icon.png";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";
import { describeStartup, greeting } from "../lib/startup";
import { pickTip } from "../lib/tips";
import { CheckIcon } from "./Icons";
import { PitchArt } from "./PitchArt";

/** How long it takes to fade out (the same as the CSS). */
const FADE_MS = 300;
/** If the app is still not ready after this long, a button lets the user in anyway (something is stuck). */
const STUCK_MS = 12000;

/**
 * Covers the app while it opens: the name, and the steps it is waiting for (the database, the settings, the
 * game). The screens load behind it, so they are ready when it fades. On a first run, with no game data
 * yet, it turns into a welcome that says what to do, and waits for a scan or for "Continue".
 */
export function StartScreen({ onFinished }: { onFinished: () => void }) {
  const { settingsLoaded, scan, dataVersion, rescan } = useApp();
  const [summary, setSummary] = useState<AppSummary | null>(null);
  const [failed, setFailed] = useState(false);
  // the user has asked to go in (a click, a key, or the button): the screen never closes by itself
  const [entered, setEntered] = useState(false);
  const [skipped, setSkipped] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [stuck, setStuck] = useState(false);
  const [forced, setForced] = useState(false);
  // a tip for this start, picked once
  const [tip] = useState(() => pickTip(Math.random()));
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
  // the screen ends only when the user has asked to go in, and the app is ready (or they chose to go in anyway)
  const go = (view.ready || forced) && entered && !welcome;

  useEffect(() => {
    if (!go) return;
    setLeaving(true);
    const t = window.setTimeout(() => finished.current(), FADE_MS);
    return () => window.clearTimeout(t);
  }, [go]);

  // A key press goes in: on the first-run welcome only Enter or Escape (carrying on without data), otherwise any key
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey || ["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
      if (welcome) {
        if (e.key === "Escape" || e.key === "Enter") skip();
      } else if (view.ready) setEntered(true);
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [welcome, view.ready]);
  /** Carry on from the first-run welcome without any data. */
  function skip() {
    setSkipped(true);
    setEntered(true);
  }
  const hello = greeting(summary);

  const scanView = describeScan(scan);
  const scanning = scan?.running === true;

  return (
    <div
      className={leaving ? "start leaving" : "start"}
      role="status"
      aria-live="polite"
      aria-label="FM Companion is starting"
      onClick={() => !welcome && view.ready && setEntered(true)}
    >
      <PitchArt />
      <div className="start-card">
        <img className="start-mark" src={icon} alt="" width={88} height={88} />
        <div className="start-name">
          FM <span>Companion</span>
        </div>

        {!welcome && (
          <>
            {hello ? (
              <div className="start-hello">
                <p className="start-greeting">{hello.title}</p>
                {hello.detail && <p className="muted">{hello.detail}</p>}
              </div>
            ) : (
              <p className="start-tag">A companion for Football Manager</p>
            )}
            <ul className="start-steps">
              {view.steps.map((s) => (
                <li key={s.label} className={s.done ? "done" : undefined}>
                  <span className="start-dot" aria-hidden="true">
                    {s.done && <CheckIcon />}
                  </span>
                  {s.label}
                </li>
              ))}
            </ul>
            {view.scanLine && <p className="start-scan muted">{view.scanLine}</p>}
            <button className="btn primary start-go" disabled={!view.ready} onClick={() => setEntered(true)}>
              {view.ready ? (
                <>
                  Get started <span className="kbd">Enter</span>
                </>
              ) : (
                "Getting ready…"
              )}
            </button>
            {!view.ready && stuck && (
              <div className="start-stuck">
                <p className="muted">This is taking longer than it should.</p>
                <button
                  className="btn"
                  onClick={(e) => {
                    e.stopPropagation();
                    setForced(true);
                    setEntered(true);
                  }}
                >
                  Continue anyway
                </button>
              </div>
            )}
          </>
        )}

        {welcome && (
          <div className="start-welcome">
            <h1>Welcome</h1>
            <p>There is no game data yet. To get started:</p>
            <ol>
              <li>Start Football Manager and load a save.</li>
              <li>Press Update below. Reading a whole save takes under a minute.</li>
            </ol>
            {scanView && (
              <p className={`start-status ${scanView.tone}`}>
                {scanView.text}
                {scanView.detail ? <span className="muted"> · {scanView.detail}</span> : null}
              </p>
            )}
            {scanView?.progress !== undefined && <progress value={scanView.progress} max={1} aria-label="Scan progress" />}
            <div className="start-actions">
              <button className="btn primary" onClick={rescan} disabled={scanning}>
                Update from the game
              </button>
              <button className="btn quiet" onClick={skip}>
                Continue without data
              </button>
            </div>
          </div>
        )}
      </div>
      {/* at the bottom of the screen: a tip */}
      <div className="start-foot">
        <p className="start-tip">
          <span>Tip</span> {tip}
        </p>
      </div>
    </div>
  );
}
