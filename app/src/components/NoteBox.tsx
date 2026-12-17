import { useEffect, useRef, useState } from "react";
import { useTranslation } from "../i18n";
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
  const { t } = useTranslation("screens");
  const { dataVersion } = useApp();
  const { touch } = useShortlists();
  const [text, setText] = useState<string | null>(null);
  const [status, setStatus] = useState<Status>("idle");
  const [problem, setProblem] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  // what is typed and not saved yet, and the timer that will save it
  const pending = useRef<string | null>(null);
  const timer = useRef<number | null>(null);
  // the last text saved (or read): saving the same text again is skipped
  const stored = useRef("");
  // track the currently displayed uid and mount state so late async saves from a previous profile never overwrite this one
  const activeUid = useRef(uid);
  activeUid.current = uid;
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const save = async (forUid: number, value: string, baseStored: string) => {
    if (value.trim() === baseStored.trim()) return;
    const isCurrent = () => mounted.current && activeUid.current === forUid;
    if (isCurrent()) setStatus("saving");
    try {
      await api.noteSet(forUid, value);
      touch();
      if (isCurrent()) {
        stored.current = value;
        setStatus("saved");
        setProblem(null);
      }
    } catch (e) {
      if (isCurrent()) {
        setStatus("error");
        setProblem(e instanceof Error ? e.message : String(e));
      }
    }
  };
  const flush = (forUid: number) => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
    const value = pending.current;
    pending.current = null;
    if (value !== null) void save(forUid, value, stored.current);
  };

  useEffect(() => {
    let cancelled = false;
    setText(null);
    setOpen(false);
    setStatus("idle");
    setProblem(null);
    setLoadError(null);
    api
      .personLists(uid)
      .then((p) => {
        if (cancelled) return;
        stored.current = p.note ?? "";
        setText(p.note ?? "");
      })
      .catch((e) => {
        if (cancelled) return;
        setLoadError(e instanceof Error ? e.message : String(e));
      });
    return () => {
      cancelled = true;
      // a note typed for this person is saved before another profile takes its place
      flush(uid);
    };
    // flush and save only use refs and stable setters
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [uid, dataVersion]);

  // collapsed unless being edited: renders as a <dt>/<dd> row inside the profile's <dl class="facts"> so the value aligns
  if (!open) {
    const has = (text ?? "").trim() !== "";
    return (
      <>
        <dt>{t("profile.note")}</dt>
        <dd className="note-dd">
          {text === null && !loadError ? (
            <span className="note-add muted" aria-busy="true">
              {t("profile.loadingNote")}
            </span>
          ) : (
            <button
              type="button"
              className={has ? "note-preview" : "note-add"}
              disabled={text === null}
              title={loadError ? "Could not load note" : has ? t("profile.editNote") : t("profile.notePlaceholder", { name })}
              onClick={() => setOpen(true)}
            >
              {has ? (
                <span className="note-text">{text}</span>
              ) : (
                <>
                  <PlusIcon /> {t("profile.addNote")}
                </>
              )}
            </button>
          )}
          {loadError && (
            <p className="note-problem" role="alert">
              Could not load note: {loadError}
            </p>
          )}
          {problem && (
            <p className="note-problem" role="alert">
              The note was not saved: {problem}
            </p>
          )}
        </dd>
      </>
    );
  }

  return (
    <>
      <dt>
        <label htmlFor={`note-${uid}`}>{t("profile.note")}</label>
      </dt>
      <dd className="note-dd">
        <textarea
          id={`note-${uid}`}
          className="note-input"
          rows={2}
          autoFocus
          maxLength={MAX_NOTE}
          placeholder={text === null ? "" : t("profile.notePlaceholder", { name })}
          disabled={text === null}
          value={text ?? ""}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              if (timer.current !== null) window.clearTimeout(timer.current);
              timer.current = null;
              pending.current = null;
              setText(stored.current);
              setStatus("idle");
              setProblem(null);
              setOpen(false);
            }
          }}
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
        {status !== "idle" && (
          <span className="muted small note-status" aria-live="polite">
            {status === "saving" ? "Saving…" : status === "saved" ? "Saved" : ""}
          </span>
        )}
        {problem && (
          <p className="note-problem" role="alert">
            The note was not saved: {problem}
          </p>
        )}
      </dd>
    </>
  );
}
