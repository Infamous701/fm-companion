import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { useShortlists } from "../lib/shortlists";
import { MAX_NOTE } from "../lib/shortlist";
import { PlusIcon } from "./Icons";

/** How long after the last key press a note is saved. */
const SAVE_AFTER_MS = 700;

type Status = "idle" | "saving" | "saved" | "error";

/**
 * The user's note on a person (one per person and save, whichever lists they are on). Saved a moment after typing
 * stops, when the box loses focus, and when the profile closes; an empty box removes the note.
 */
export function NoteBox({ uid, name }: { uid: number; name: string }) {
  const { dataVersion } = useApp();
  const { touch } = useShortlists();
  const [text, setText] = useState<string | null>(null);
  const [status, setStatus] = useState<Status>("idle");
  const [problem, setProblem] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  // what is typed and not saved yet, and the timer that will save it
  const pending = useRef<string | null>(null);
  const timer = useRef<number | null>(null);
  // the last text saved (or read): saving the same text again is skipped
  const stored = useRef("");

  const save = async (forUid: number, value: string) => {
    if (value.trim() === stored.current.trim()) return;
    setStatus("saving");
    try {
      await api.noteSet(forUid, value);
      stored.current = value;
      setStatus("saved");
      setProblem(null);
      touch();
    } catch (e) {
      setStatus("error");
      setProblem(e instanceof Error ? e.message : String(e));
    }
  };
  const flush = (forUid: number) => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
    const value = pending.current;
    pending.current = null;
    if (value !== null) void save(forUid, value);
  };

  useEffect(() => {
    let cancelled = false;
    setText(null);
    setOpen(false);
    setStatus("idle");
    api
      .personLists(uid)
      .then((p) => {
        if (cancelled) return;
        stored.current = p.note ?? "";
        setText(p.note ?? "");
      })
      .catch(() => !cancelled && setText(""));
    return () => {
      cancelled = true;
      // a note typed for this person is saved before another profile takes its place
      flush(uid);
    };
    // flush and save only use refs and stable setters
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [uid, dataVersion]);

  // collapsed unless being edited: an empty note is one slim line, a filled one a short preview
  if (!open) {
    const has = (text ?? "").trim() !== "";
    return (
      <div className="note-box">
        <button
          type="button"
          className={has ? "note-preview" : "note-add"}
          disabled={text === null}
          title={has ? "Edit note" : `Add a note on ${name}, for this save`}
          onClick={() => setOpen(true)}
        >
          {has ? (
            <>
              <span className="note-tag">Note</span>
              <span className="note-text">{text}</span>
            </>
          ) : text === null ? null : (
            <>
              <PlusIcon /> Add note
            </>
          )}
        </button>
        {problem && (
          <p className="note-problem" role="alert">
            The note was not saved: {problem}
          </p>
        )}
      </div>
    );
  }

  return (
    <div className="note-box">
      <label className="note-label" htmlFor={`note-${uid}`}>
        Note
        <span className="muted small" aria-live="polite">
          {status === "saving" ? "Saving…" : status === "saved" ? "Saved" : ""}
        </span>
      </label>
      <textarea
        id={`note-${uid}`}
        className="note-input"
        rows={2}
        autoFocus
        maxLength={MAX_NOTE}
        placeholder={text === null ? "" : `Your notes on ${name}, for this save`}
        disabled={text === null}
        value={text ?? ""}
        onChange={(e) => {
          setText(e.target.value);
          setStatus("idle");
          pending.current = e.target.value;
          if (timer.current !== null) window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => flush(uid), SAVE_AFTER_MS);
        }}
        onBlur={() => {
          flush(uid);
          setOpen(false);
        }}
      />
      {problem && (
        <p className="note-problem" role="alert">
          The note was not saved: {problem}
        </p>
      )}
    </div>
  );
}
