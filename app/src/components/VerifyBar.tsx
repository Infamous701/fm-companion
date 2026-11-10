import { useState } from "react";
import type { VerificationMark } from "../bindings";
import { formatScanTime } from "../lib/format";

/** "Does this match FM?": records the answer for the person being shown. */
export function VerifyBar({ mark, busy, onMatch, onMismatch, onClear }: {
  mark: VerificationMark | null;
  busy: boolean;
  onMatch: () => void;
  onMismatch: (note: string) => void;
  onClear: () => void;
}) {
  const [writing, setWriting] = useState(false);
  const [note, setNote] = useState("");

  return (
    <section className="card verify-bar" aria-label="Verification">
      <div className="verify-row">
        <strong>Does this match what FM shows?</strong>
        <button className="btn good" disabled={busy} onClick={onMatch}>
          Matches
        </button>
        <button className="btn bad" disabled={busy} onClick={() => setWriting(true)}>
          Doesn't match
        </button>
        {mark && (
          <button className="btn quiet" disabled={busy} onClick={onClear}>
            Clear mark
          </button>
        )}
      </div>
      {writing && (
        <div className="verify-note">
          <label htmlFor="mismatch-note">What is different? (the field, what FM shows, what is shown here)</label>
          <textarea id="mismatch-note" rows={3} value={note} onChange={(e) => setNote(e.target.value)} autoFocus />
          <div className="verify-row">
            <button
              className="btn bad"
              disabled={busy}
              onClick={() => {
                onMismatch(note);
                setWriting(false);
                setNote("");
              }}
            >
              Save as a mismatch
            </button>
            <button className="btn quiet" onClick={() => setWriting(false)}>
              Cancel
            </button>
          </div>
        </div>
      )}
      {mark && (
        <p className={`mark ${mark.result}`}>
          {mark.result === "match" ? "Marked as matching" : "Marked as NOT matching"} on {formatScanTime(mark.checked_at)}{" "}
          <span className="muted">
            (scan {mark.scan_id}, layout {mark.layout_id})
          </span>
          {mark.note ? <span> — {mark.note}</span> : null}
        </p>
      )}
    </section>
  );
}
