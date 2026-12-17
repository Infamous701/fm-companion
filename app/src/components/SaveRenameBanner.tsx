import { useEffect, useState } from "react";
import type { SaveRenameMatch } from "../bindings";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatDate } from "../lib/format";

/**
 * Shown when the latest scanned save has a new name or Cloud/Local flag but matches an older save's PA world
 * fingerprint. One click merges the renamed save back into the existing career (preserving shortlists, notes
 * and scan history); "Keep separate" remembers the choice so intentional Save As forks are never nagged again.
 */
export function SaveRenameBanner() {
  const { t } = useTranslation();
  const { dataVersion, refreshData } = useApp();
  const [match, setMatch] = useState<SaveRenameMatch | null>(null);
  const [busy, setBusy] = useState<"merge" | "dismiss" | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setError(null);
    api
      .saveRenameMatch()
      .then((m) => !cancelled && setMatch(m))
      .catch(() => !cancelled && setMatch(null));
    return () => {
      cancelled = true;
    };
  }, [dataVersion]);

  if (!match) return null;

  const oldName = match.matched_name?.trim() || match.matched_manager;
  const oldStorage = match.matched_cloud === true ? t("common.cloud") : match.matched_cloud === false ? t("common.local") : null;
  const details: string[] = [];
  if (oldStorage) details.push(oldStorage);
  if (match.matched_last_date) details.push(t("banners.saveRename.lastScanned", { date: formatDate(match.matched_last_date) }));
  if (match.matched_shortlists > 0) {
    details.push(t("banners.saveRename.shortlisted", { count: match.matched_shortlists }));
  }
  if (match.matched_notes > 0) {
    details.push(t("banners.saveRename.note", { count: match.matched_notes }));
  }

  const onMerge = async () => {
    setBusy("merge");
    setError(null);
    try {
      await api.mergeSaves(match.current_save_id, match.matched_save_id);
      setMatch(null);
      refreshData();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const onDismiss = async () => {
    setBusy("dismiss");
    setError(null);
    try {
      await api.dismissSaveMatch(match.current_save_id, match.matched_save_id);
      setMatch(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="banner warn" role="status">
      <span className="banner-body">
        <span>
          <strong>{t("banners.saveRename.heading")}</strong> {t("banners.saveRename.bodyPrefix")} <strong>{oldName}</strong>
          {details.length > 0 ? ` (${details.join(" · ")})` : ""}. {t("banners.saveRename.bodySuffix")}
          {error ? <span className="field-error"> {error}</span> : null}
        </span>
      </span>
      <span className="banner-actions">
        <button type="button" className="btn primary" disabled={busy !== null} onClick={onMerge}>
          {busy === "merge" ? t("banners.saveRename.merging") : t("banners.saveRename.continueSave", { name: oldName })}
        </button>
        <button type="button" className="btn" disabled={busy !== null} onClick={onDismiss}>
          {busy === "dismiss" ? t("common.saving") : t("banners.saveRename.keepSeparate")}
        </button>
      </span>
    </div>
  );
}
