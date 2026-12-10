import { useEffect, useState } from "react";
import type { AppSummary } from "../bindings";
import { CompareTrayBar } from "../components/CompareTray";
import { CopyButton } from "../components/CopyButton";
import { RefreshIcon } from "../components/Icons";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatDate, formatDuration, formatNumber, formatScanTime, formatSize } from "../lib/format";
import { saveLabel, saveStorage } from "../lib/saveLabel";
import { describeScan } from "../lib/scanBar";

type Load<T> = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: T };

export function Summary() {
  const [summary, setSummary] = useState<Load<AppSummary>>({ state: "loading" });
  const [retrySeq, setRetrySeq] = useState(0);
  const { dataVersion } = useApp();

  useEffect(() => {
    let cancelled = false;
    setSummary((s) => (s.state === "ready" ? s : { state: "loading" }));
    api
      .summary()
      .then((value) => !cancelled && setSummary({ state: "ready", value }))
      .catch((e: Error) => !cancelled && setSummary({ state: "error", message: e.message }));
    return () => {
      cancelled = true;
    };
  }, [dataVersion, retrySeq]);

  return (
    <>
      <CompareTrayBar />
      {summary.state === "loading" && <p className="muted">Opening the database…</p>}
      {summary.state === "error" && (
        <section className="card problem" role="alert">
          <h2>The database could not be opened</h2>
          <p>{summary.message}</p>
          <button type="button" className="btn" onClick={() => setRetrySeq((n) => n + 1)}>
            Retry
          </button>
        </section>
      )}
      {summary.state === "ready" && <SummaryCards data={summary.value} />}
    </>
  );
}

function SummaryCards({ data }: { data: AppSummary }) {
  const { scan: scanStatus, rescan } = useApp();
  const scanView = describeScan(scanStatus, { hasData: data.summary.latest_scan != null });
  const s = data.summary;
  const scan = s.latest_scan;

  const updateDisabledTitle = !scanView?.canUpdate
    ? scanStatus?.running
      ? "A scan is already running"
      : "Waiting for scan status"
    : undefined;

  if (!scan) {
    return (
      <section className="card">
        <div className="card-title">
          <h2>No scan yet</h2>
          <button className="btn primary" onClick={rescan} disabled={!scanView?.canUpdate} title={updateDisabledTitle}>
            <RefreshIcon /> Update from the game
          </button>
        </div>
        <p>
          The database is empty. Start Football Manager and load a save: the app reads it when it opens, or press Update
          from the game.
        </p>
        <p className="muted summary-path">
          <span>
            Database: <code>{data.db_path}</code>
          </span>
          <CopyButton text={data.db_path} label="Copy database path" />
        </p>
        <p className="muted summary-path">
          <span>
            App log: <code>{data.log_path}</code>
          </span>
          <CopyButton text={data.log_path} label="Copy app log path" />
        </p>
      </section>
    );
  }

  return (
    <>
      <section className="card">
        <div className="card-title">
          <h2>
            {saveLabel(scan)}
            {saveStorage(scan) ? <span className="muted"> · {saveStorage(scan)}</span> : null}
            {scan.my_club ? <span className="muted"> · {scan.my_club}</span> : null}
          </h2>
          <button className="btn" onClick={rescan} disabled={!scanView?.canUpdate} title={updateDisabledTitle}>
            <RefreshIcon /> {scanStatus?.running ? "Updating…" : "Update from the game"}
          </button>
        </div>
        <dl className="facts">
          <dt>Game</dt>
          <dd>
            {scan.game} {scan.game_version}
          </dd>
          <dt>In-game date</dt>
          <dd>{formatDate(scan.game_date)}</dd>
          <dt>Scanned</dt>
          <dd>
            {formatScanTime(scan.scanned_at)} <span className="muted">(took {formatDuration(scan.duration_ms)})</span>
          </dd>
          <dt>Layout</dt>
          <dd>
            {scan.layout_id}{" "}
            {scan.layout_verified ? (
              <span className="badge ok">exact match</span>
            ) : (
              <span className="badge warn">no exact match: data may be wrong</span>
            )}
          </dd>
        </dl>
        {scan.warnings.length > 0 && (
          <div className="notice-warn scan-warnings" role="status">
            <p>This scan could not read everything:</p>
            <ul>
              {scan.warnings.map((w) => (
                <li key={w}>{w}</li>
              ))}
            </ul>
          </div>
        )}
      </section>

      <section className="card">
        <h2>In the database</h2>
        <div className="stats">
          <Stat label="Players" value={s.players} />
          <Stat label="Staff" value={s.staff} />
          <Stat label="Clubs" value={s.clubs} />
          <Stat label="Teams" value={s.teams} />
          <Stat label="Scans" value={s.scans} />
          <Stat label="Scan snapshots" value={s.history_rows} title="Player and staff snapshots saved across scans" />
        </div>
        <p className="muted summary-path">
          <span>
            Database: <code>{data.db_path}</code> · {formatSize(data.db_size_mb)} · schema version {s.schema_version}
          </span>
          <CopyButton text={data.db_path} label="Copy database path" />
        </p>
        <p className="muted summary-path">
          <span>
            App log: <code>{data.log_path}</code>
          </span>
          <CopyButton text={data.log_path} label="Copy app log path" />
        </p>
        {s.age_is_approximate && (
          <p className="notice-warn">
            The in-game date was not read, so ages are approximate (counted from {formatDate(s.reference_date)}).
          </p>
        )}
      </section>
    </>
  );
}

function Stat({ label, value, title }: { label: string; value: number; title?: string }) {
  return (
    <div className="stat" title={title}>
      <div className="stat-value">{formatNumber(value)}</div>
      <div className="stat-label">{label}</div>
    </div>
  );
}
