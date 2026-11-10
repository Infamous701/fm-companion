import { useEffect, useState } from "react";
import type { AppSummary } from "./bindings";
import { api } from "./lib/api";
import { formatDate, formatDuration, formatNumber, formatScanTime, formatSize } from "./lib/format";

type Load<T> = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: T };

export function App() {
  const [summary, setSummary] = useState<Load<AppSummary>>({ state: "loading" });

  useEffect(() => {
    let cancelled = false;
    api
      .summary()
      .then((value) => !cancelled && setSummary({ state: "ready", value }))
      .catch((e: Error) => !cancelled && setSummary({ state: "error", message: e.message }));
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <main className="page">
      <header className="page-head">
        <h1>FM Companion</h1>
        <p className="muted">Reads your Football Manager save into a database you can search.</p>
      </header>
      {summary.state === "loading" && <p className="muted">Opening the database…</p>}
      {summary.state === "error" && (
        <section className="card problem" role="alert">
          <h2>The database could not be opened</h2>
          <p>{summary.message}</p>
        </section>
      )}
      {summary.state === "ready" && <Summary data={summary.value} />}
    </main>
  );
}

function Summary({ data }: { data: AppSummary }) {
  const s = data.summary;
  const scan = s.latest_scan;

  if (!scan) {
    return (
      <section className="card">
        <h2>No scan yet</h2>
        <p>
          The database is empty. With Football Manager running and a save loaded, run{" "}
          <code>fm-cli scan</code> from the project folder, then reopen this window.
        </p>
        <p className="muted">
          Database: <code>{data.db_path}</code>
        </p>
      </section>
    );
  }

  return (
    <>
      <section className="card">
        <h2>
          {scan.manager_name}
          {scan.my_club ? <span className="muted"> · {scan.my_club}</span> : null}
        </h2>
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
      </section>

      <section className="card">
        <h2>In the database</h2>
        <div className="stats">
          <Stat label="Players" value={s.players} />
          <Stat label="Staff" value={s.staff} />
          <Stat label="Clubs" value={s.clubs} />
          <Stat label="Teams" value={s.teams} />
          <Stat label="Scans" value={s.scans} />
          <Stat label="History rows" value={s.history_rows} />
        </div>
        <p className="muted">
          {data.db_path} · {formatSize(data.db_size_mb)} · schema version {s.schema_version}
        </p>
        <p className="muted">
          App log: <code>{data.log_path}</code>
        </p>
        {s.age_is_approximate && (
          <p className="badge warn">
            The in-game date was not read, so ages are approximate (counted from {formatDate(s.reference_date)}).
          </p>
        )}
      </section>
    </>
  );
}

function Stat({ label, value }: { label: string; value: number }) {
  return (
    <div className="stat">
      <div className="stat-value">{formatNumber(value)}</div>
      <div className="stat-label">{label}</div>
    </div>
  );
}
