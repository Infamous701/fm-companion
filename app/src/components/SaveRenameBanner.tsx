import { useEffect, useState } from "react";
import type { SaveRenameMatch } from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatDate } from "../lib/format";

function storageWord(cloud: boolean | null): string | null {
  return cloud === true ? "Cloud" : cloud === false ? "Local" : null;
}

/**
 * Shown when the latest scanned save has a new name or Cloud/Local flag but matches an older save's PA world
 * fingerprint. One click merges the renamed save back into the existing career (preserving shortlists, notes
 * and scan history); "Keep separate" remembers the choice so intentional Save As forks are never nagged again.
 */
export function SaveRenameBanner() {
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
  const oldStorage = storageWord(match.matched_cloud);
  const details: string[] = [];
  if (oldStorage) details.push(oldStorage);
  if (match.matched_last_date) details.push(`last scanned ${formatDate(match.matched_last_date)}`);
  if (match.matched_shortlists > 0) {
    details.push(`${match.matched_shortlists} shortlisted`);
  }
  if (match.matched_notes > 0) {
    details.push(`${match.matched_notes} ${match.matched_notes === 1 ? "note" : "notes"}`);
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
          <strong>Renamed save?</strong> This looks like the same career as <strong>{oldName}</strong>
          {details.length > 0 ? ` (${details.join(" · ")})` : ""}. Bring your shortlists, notes and history over?
          {error ? <span className="field-error"> {error}</span> : null}
        </span>
      </span>
      <span className="banner-actions">
        <button type="button" className="btn primary" disabled={busy !== null} onClick={onMerge}>
          {busy === "merge" ? "Merging…" : `Continue ${oldName}`}
        </button>
        <button type="button" className="btn" disabled={busy !== null} onClick={onDismiss}>
          {busy === "dismiss" ? "Saving…" : "Keep separate"}
        </button>
      </span>
    </div>
  );
}
