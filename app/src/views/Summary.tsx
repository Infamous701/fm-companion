import { useEffect, useState } from "react";
import type { AppSummary, SaveOverview } from "../bindings";
import { useTranslation } from "../i18n";
import { CopyButton } from "../components/CopyButton";
import { RefreshIcon } from "../components/Icons";
import { Modal } from "../components/Modal";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatDate, formatDuration, formatNumber, formatScanTime, formatSize } from "../lib/format";
import { saveLabel, saveStorage } from "../lib/saveLabel";
import { describeScan } from "../lib/scanBar";
import { translateWarning } from "../lib/warnings";

type Load<T> = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: T };

export function Summary() {
  const { t } = useTranslation("screens");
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
      {summary.state === "loading" && <p className="muted">{t("summary.openingDb")}</p>}
      {summary.state === "error" && (
        <section className="card problem" role="alert">
          <h2>{t("summary.openErrorTitle")}</h2>
          <p>{summary.message}</p>
          <button type="button" className="btn" onClick={() => setRetrySeq((n) => n + 1)}>
            {t("summary.retry")}
          </button>
        </section>
      )}
      {summary.state === "ready" && <SummaryCards data={summary.value} />}
    </>
  );
}

function SummaryCards({ data }: { data: AppSummary }) {
  const { t } = useTranslation(["screens", "common"]);
  const { scan: scanStatus, rescan } = useApp();
  const scanView = describeScan(scanStatus, { hasData: data.summary.latest_scan != null });
  const s = data.summary;
  const scan = s.latest_scan;

  const updateDisabledTitle = !scanView?.canUpdate
    ? scanStatus?.running
      ? t("screens:summary.scanAlreadyRunning")
      : t("screens:summary.waitingScanStatus")
    : undefined;

  if (!scan) {
    return (
      <section className="card">
        <div className="card-title">
          <h2>{t("screens:summary.noScanYet")}</h2>
          <button className="btn primary" onClick={rescan} disabled={!scanView?.canUpdate} title={updateDisabledTitle}>
            <RefreshIcon /> {t("common:nav.updateFromGame")}
          </button>
        </div>
        <p>{t("screens:summary.emptyDbBody")}</p>
        <p className="muted summary-path">
          <span>
            {t("screens:summary.databaseLabel")} <code>{data.db_path}</code>
          </span>
          <CopyButton text={data.db_path} label={t("screens:summary.copyDbPath")} />
        </p>
        <p className="muted summary-path">
          <span>
            {t("screens:summary.appLogLabel")} <code>{data.log_path}</code>
          </span>
          <CopyButton text={data.log_path} label={t("screens:summary.copyLogPath")} />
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
            <RefreshIcon /> {scanStatus?.running ? t("screens:summary.updating") : t("common:nav.updateFromGame")}
          </button>
        </div>
        <dl className="facts">
          <dt>{t("screens:summary.game")}</dt>
          <dd>
            {scan.game} {scan.game_version}
          </dd>
          <dt>{t("screens:summary.inGameDate")}</dt>
          <dd>{formatDate(scan.game_date)}</dd>
          <dt>{t("screens:summary.scanned")}</dt>
          <dd>
            {formatScanTime(scan.scanned_at)}{" "}
            <span className="muted">{t("screens:summary.took", { duration: formatDuration(scan.duration_ms) })}</span>
          </dd>
          <dt>{t("screens:summary.layout")}</dt>
          <dd>
            {scan.layout_id}{" "}
            {scan.layout_verified ? (
              <span className="badge ok">{t("screens:summary.exactMatch")}</span>
            ) : (
              <span className="badge warn">{t("screens:summary.noExactMatch")}</span>
            )}
          </dd>
        </dl>
        {scan.warnings.length > 0 && (
          <div className="notice-warn scan-warnings" role="status">
            <p>{t("screens:summary.warningsLead")}</p>
            <ul>
              {scan.warnings.map((w) => (
                <li key={w}>{translateWarning(w)}</li>
              ))}
            </ul>
          </div>
        )}
      </section>

      <section className="card">
        <h2>{t("screens:summary.inDatabase")}</h2>
        <div className="stats">
          <Stat label={t("screens:summary.players")} value={s.players} />
          <Stat label={t("screens:summary.staff")} value={s.staff} />
          <Stat label={t("screens:summary.clubs")} value={s.clubs} />
          <Stat label={t("screens:summary.teams")} value={s.teams} />
          <Stat label={t("screens:summary.scans")} value={s.scans} />
          <Stat label={t("screens:summary.scanSnapshots")} value={s.history_rows} title={t("screens:summary.scanSnapshotsTitle")} />
        </div>
        <p className="muted summary-path">
          <span>
            {t("screens:summary.databaseLabel")} <code>{data.db_path}</code> · {formatSize(data.db_size_mb)} ·{" "}
            {t("screens:summary.schemaVersion", { version: s.schema_version })}
          </span>
          <CopyButton text={data.db_path} label={t("screens:summary.copyDbPath")} />
        </p>
        <p className="muted summary-path">
          <span>
            {t("screens:summary.appLogLabel")} <code>{data.log_path}</code>
          </span>
          <CopyButton text={data.log_path} label={t("screens:summary.copyLogPath")} />
        </p>
        {s.age_is_approximate && (
          <p className="notice-warn">
            {t("screens:summary.ageApproximate", { date: formatDate(s.reference_date) })}
          </p>
        )}
      </section>

      <SavesCard />
    </>
  );
}

function SavesCard() {
  const { t } = useTranslation(["screens", "common"]);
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
  const saveStorageWord = (sv: SaveOverview) =>
    sv.cloud === true ? t("common:common.cloud") : sv.cloud === false ? t("common:common.local") : null;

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
    <section className="card" aria-label={t("screens:summary.savesTitle")}>
      <div className="card-title">
        <h2>{t("screens:summary.savesTitle")}</h2>
      </div>
      <p className="muted" style={{ marginTop: 0 }}>
        {t("screens:summary.savesHint")}
      </p>
      <div className="staff-table-wrap">
        <table className="squad-table">
          <thead>
            <tr>
              <th>{t("screens:summary.colSave")}</th>
              <th>{t("screens:summary.colStorage")}</th>
              <th>{t("screens:summary.colManager")}</th>
              <th>{t("screens:summary.colLastDate")}</th>
              <th className="num">{t("screens:summary.colScans")}</th>
              <th className="num">{t("screens:summary.colShortlisted")}</th>
              <th className="num">{t("screens:summary.colNotes")}</th>
              {current && saves.length > 1 && <th className="num">{t("screens:summary.colAction")}</th>}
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
                    {sv.is_current && <span className="badge ok">{t("screens:summary.currentBadge")}</span>}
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
                          title={t("screens:summary.continueSaveTitle")}
                          onClick={() => {
                            setError(null);
                            setConfirmTarget(sv);
                          }}
                        >
                          {t("screens:summary.continueSave")}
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
            const curFull = curStorage ? `${curName} (${curStorage})` : curName;
            const tgtFull = tgtStorage ? `${tgtName} (${tgtStorage})` : tgtName;
            return (
              <>
                <h2 id="merge-save-title">{t("screens:summary.mergeTitle")}</h2>
                <p id="merge-save-detail" className="muted">
                  {t("screens:summary.mergeConfirm", { current: curFull, target: tgtFull })}
                </p>
                <ul className="muted" style={{ margin: "0 0 10px", paddingLeft: "18px", fontSize: "var(--text-sm)", display: "flex", flexDirection: "column", gap: "4px" }}>
                  <li>
                    {t("screens:summary.mergeBulletScans", {
                      count: current.scan_count,
                      current: curName,
                      target: tgtName,
                    })}
                  </li>
                  <li>
                    {t("screens:summary.mergeBulletKeep", {
                      shortlisted: formatNumber(confirmTarget.shortlist_entries),
                      notes: t("common:banners.saveRename.note", { count: confirmTarget.notes_count }),
                      target: tgtName,
                    })}
                  </li>
                  <li>{t("screens:summary.mergeBulletRename", { current: curFull })}</li>
                </ul>
                <p className="notice-warn" style={{ margin: "0 0 12px" }}>
                  {t("screens:summary.mergeWarning")}
                </p>
                {error && (
                  <p className="field-error" role="alert">
                    {error}
                  </p>
                )}
                <div className="close-confirm-actions">
                  <button type="button" className="btn" disabled={merging} onClick={close}>
                    {t("common:common.cancel")}
                  </button>
                  <button type="button" className="btn primary" disabled={merging} onClick={onConfirmMerge}>
                    {merging ? t("common:banners.saveRename.merging") : t("screens:summary.mergeButton")}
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
