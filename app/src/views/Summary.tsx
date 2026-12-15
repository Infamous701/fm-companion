import { useEffect, useState } from "react";
import type { AppSummary, SaveOverview } from "../bindings";
import { CopyButton } from "../components/CopyButton";
import { RefreshIcon } from "../components/Icons";
import { Modal } from "../components/Modal";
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

      <SavesCard />
    </>
  );
}

function SavesCard() {
  const { dataVersion, refreshData } = useApp();
  const [saves, setSaves] = useState<SaveOverview[] | null>(null);
  const [confirmTarget, setConfirmTarget] = useState<SaveOverview | null>(null);
  const [merging, setMerging] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .listSaves()
      .then((rows) => !cancelled && setSaves(rows))
      .catch(() => !cancelled && setSaves(null));
    return () => {
      cancelled = true;
    };
  }, [dataVersion]);

  if (!saves || saves.length === 0) return null;

  const current = saves.find((sv) => sv.is_current) ?? null;
  const saveTitle = (sv: SaveOverview) => sv.save_name?.trim() || sv.manager_name;
  const saveStorageWord = (sv: SaveOverview) => (sv.cloud === true ? "Cloud" : sv.cloud === false ? "Local" : null);

  const onConfirmMerge = async () => {
    if (!current || !confirmTarget) return;
    setMerging(true);
    setError(null);
    try {
      await api.mergeSaves(current.save_id, confirmTarget.save_id);
      setConfirmTarget(null);
      refreshData();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setMerging(false);
    }
  };

  return (
    <section className="card" aria-label="Saves in this database">
      <div className="card-title">
        <h2>Saves in this database</h2>
      </div>
      <p className="muted" style={{ marginTop: 0 }}>
        Shortlists, notes and scan history are kept separately per save. If you renamed a save or moved it between
        Cloud and Local, you can continue the earlier save here.
      </p>
      <div className="staff-table-wrap">
        <table className="squad-table">
          <thead>
            <tr>
              <th>Save</th>
              <th>Storage</th>
              <th>Manager</th>
              <th>Last in-game date</th>
              <th className="num">Scans</th>
              <th className="num">Shortlisted</th>
              <th className="num">Notes</th>
              {current && saves.length > 1 && <th className="num">Action</th>}
            </tr>
          </thead>
          <tbody>
            {saves.map((sv) => {
              const title = saveTitle(sv);
              const storage = saveStorageWord(sv) ?? "—";
              return (
                <tr key={sv.save_id}>
                  <td>
                    <strong>{title}</strong>{" "}
                    {sv.is_current && <span className="badge ok">Current</span>}
                  </td>
                  <td className="muted">{storage}</td>
                  <td className="muted">{sv.manager_name}</td>
                  <td className="muted">{sv.last_game_date ? formatDate(sv.last_game_date) : "—"}</td>
                  <td className="num">{formatNumber(sv.scan_count)}</td>
                  <td className="num">{formatNumber(sv.shortlist_entries)}</td>
                  <td className="num">{formatNumber(sv.notes_count)}</td>
                  {current && saves.length > 1 && (
                    <td className="num">
                      {sv.is_current ? (
                        <span className="muted">—</span>
                      ) : (
                        <button
                          type="button"
                          className="btn"
                          title="Move the current save's scans onto this career and adopt its new file name"
                          onClick={() => {
                            setError(null);
                            setConfirmTarget(sv);
                          }}
                        >
                          Continue this save
                        </button>
                      )}
                    </td>
                  )}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {current && confirmTarget && (
        <Modal
          onClose={() => !merging && setConfirmTarget(null)}
          backdropClassName="close-confirm-backdrop"
          className="close-confirm"
          ariaLabelledBy="merge-save-title"
          ariaDescribedBy="merge-save-detail"
        >
          {(close) => {
            const curName = saveTitle(current);
            const curStorage = saveStorageWord(current);
            const tgtName = saveTitle(confirmTarget);
            const tgtStorage = saveStorageWord(confirmTarget);
            return (
              <>
                <h2 id="merge-save-title">Merge saves?</h2>
                <p id="merge-save-detail" className="muted">
                  Merge <strong>{curName}</strong>
                  {curStorage ? ` (${curStorage})` : ""} into <strong>{tgtName}</strong>
                  {tgtStorage ? ` (${tgtStorage})` : ""}?
                </p>
                <ul className="muted" style={{ margin: "0 0 10px", paddingLeft: "18px", fontSize: "var(--text-sm)", display: "flex", flexDirection: "column", gap: "4px" }}>
                  <li>
                    Moves <strong>{formatNumber(current.scan_count)}</strong>{" "}
                    {current.scan_count === 1 ? "scan" : "scans"} (plus any new shortlists and notes) from{" "}
                    <strong>{curName}</strong> onto <strong>{tgtName}</strong>.
                  </li>
                  <li>
                    Keeps all <strong>{formatNumber(confirmTarget.shortlist_entries)}</strong> shortlisted and{" "}
                    <strong>{formatNumber(confirmTarget.notes_count)}</strong>{" "}
                    {confirmTarget.notes_count === 1 ? "note" : "notes"} from <strong>{tgtName}</strong>.
                  </li>
                  <li>
                    Updates the career name to <strong>{curName}</strong>
                    {curStorage ? ` (${curStorage})` : ""} so future scans stay linked to it, and removes the duplicate
                    entry.
                  </li>
                </ul>
                <p className="notice-warn" style={{ margin: "0 0 12px" }}>
                  This cannot be undone. Only merge saves that belong to the same Football Manager career.
                </p>
                {error && (
                  <p className="field-error" role="alert">
                    {error}
                  </p>
                )}
                <div className="close-confirm-actions">
                  <button type="button" className="btn" disabled={merging} onClick={close}>
                    Cancel
                  </button>
                  <button type="button" className="btn primary" disabled={merging} onClick={onConfirmMerge}>
                    {merging ? "Merging…" : "Merge saves"}
                  </button>
                </div>
              </>
            );
          }}
        </Modal>
      )}
    </section>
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
