// The save's shortlists, shared by every screen: the lists, who is on each, and the changes. Read once and again after
// every change and every new scan; `version` goes up each time, so a list filtered by a shortlist reads again.

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { Shortlist, ShortlistEntry } from "../bindings";
import { CloseIcon } from "../components/Icons";
import { api } from "./api";
import { useApp } from "./context";
import { membership } from "./shortlist";

const UNDO_MS = 8000;

interface ShortlistsValue {
  /** The save's lists, oldest first (the first is the default list). */
  lists: Shortlist[];
  /** The lists a person is on, oldest first; empty when on none. */
  listsOf: (uid: number) => readonly number[];
  /** Stored entries (with original `added_at` dates) matching `uids` on `list` (or all lists when null/omitted). */
  entriesOf: (uids: readonly number[], list?: number | null) => ShortlistEntry[];
  /** Deduplicated count of unique people across all shortlists in this save. */
  totalUnique: number;
  /** Goes up after every change, so screens showing a shortlist read it again. */
  version: number;
  /** The last change that failed, in words; cleared by the next change that works. */
  error: string | null;
  /** On the default list (made as "Shortlist" when there is none yet). */
  addDefault: (uid: number) => Promise<void>;
  set: (uid: number, list: number, on: boolean) => Promise<void>;
  /** Off every list (with an 8-second Undo toast). */
  clear: (uid: number, name?: string) => Promise<void>;
  /** Several people at once. Each gives how many changed (new on the list, moved, entries removed), or null if it failed. */
  addMany: (uids: number[], list: number) => Promise<number | null>;
  moveMany: (uids: number[], from: number, to: number) => Promise<number | null>;
  /** Off one list, or with null off every list. */
  removeMany: (uids: number[], list: number | null) => Promise<number | null>;
  /** Restores previously removed entries with their original `added_at` dates. */
  restoreEntries: (entries: ShortlistEntry[]) => Promise<number | null>;
  /** Off the default list (what the star does for someone who is on it and nowhere else). */
  removeDefault: (uid: number) => Promise<void>;
  /** Makes another list the default, the one a star adds to. */
  setDefault: (id: number) => Promise<void>;
  /** Makes a list; with `uid`, puts that person on it. The new list's id, or null if it failed. */
  create: (name: string, uid?: number) => Promise<number | null>;
  rename: (id: number, name: string) => Promise<boolean>;
  remove: (id: number) => Promise<boolean>;
  /** A note changed: lists filtered by notes read again. */
  touch: () => void;
}

const NONE: readonly number[] = [];

const Ctx = createContext<ShortlistsValue>({
  lists: [],
  listsOf: () => NONE,
  entriesOf: () => [],
  totalUnique: 0,
  version: 0,
  error: null,
  addDefault: async () => {},
  set: async () => {},
  clear: async () => {},
  addMany: async () => null,
  moveMany: async () => null,
  removeMany: async () => null,
  restoreEntries: async () => null,
  removeDefault: async () => {},
  setDefault: async () => {},
  create: async () => null,
  rename: async () => false,
  remove: async () => false,
  touch: () => {},
});

export const useShortlists = (): ShortlistsValue => useContext(Ctx);

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function ShortlistsProvider({ children }: { children: ReactNode }) {
  const { dataVersion } = useApp();
  const [lists, setLists] = useState<Shortlist[]>([]);
  const [entries, setEntries] = useState<ShortlistEntry[]>([]);
  const [members, setMembers] = useState<Map<number, number[]>>(new Map());
  const [version, setVersion] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<{ text: string; undo: () => Promise<void> } | null>(null);
  const [undoing, setUndoing] = useState(false);
  const toastTimer = useRef<number | null>(null);
  // only the latest read is kept (a slow earlier one must not overwrite a newer answer)
  const reads = useRef(0);

  const dismissToast = useCallback(() => {
    setToast(null);
    if (toastTimer.current !== null) {
      window.clearTimeout(toastTimer.current);
      toastTimer.current = null;
    }
  }, []);

  useEffect(() => () => void (toastTimer.current !== null && window.clearTimeout(toastTimer.current)), []);

  const showUndoToast = useCallback(
    (text: string, undo: () => Promise<void>) => {
      setToast({ text, undo });
      if (toastTimer.current !== null) window.clearTimeout(toastTimer.current);
      toastTimer.current = window.setTimeout(() => {
        setToast(null);
        toastTimer.current = null;
      }, UNDO_MS);
    },
    [],
  );

  const reload = useCallback(async () => {
    const n = ++reads.current;
    try {
      const [l, e] = await Promise.all([api.shortlists(), api.shortlistEntries()]);
      if (n !== reads.current) return;
      setLists(l);
      setEntries(e);
      setMembers(membership(e));
    } catch {
      /* no database yet, or it cannot be read: no stars; the screens say why */
    }
    setVersion((v) => v + 1);
  }, []);

  useEffect(() => {
    void reload();
  }, [reload, dataVersion]);

  /** Runs a change, then reads everything again; a failure is kept in `error`. */
  const change = useCallback(
    async <T,>(run: () => Promise<T>, failed: T): Promise<T> => {
      try {
        const out = await run();
        setError(null);
        await reload();
        return out;
      } catch (e) {
        setError(message(e));
        await reload();
        return failed;
      }
    },
    [reload],
  );

  const value = useMemo<ShortlistsValue>(
    () => ({
      lists,
      listsOf: (uid) => members.get(uid) ?? NONE,
      entriesOf: (uids, list = null) => {
        const set = new Set(uids);
        return entries.filter((e) => set.has(e.uid) && (list === null || e.list === list));
      },
      totalUnique: members.size,
      version,
      error,
      addDefault: (uid) => change(async () => void (await api.shortlistSet(uid, null, true)), undefined),
      set: (uid, list, on) => change(async () => void (await api.shortlistSet(uid, list, on)), undefined),
      clear: (uid, name) =>
        change(async () => {
          const saved = entries.filter((e) => e.uid === uid);
          const removed = await api.shortlistClear(uid);
          if (removed > 0 && saved.length > 0) {
            showUndoToast(`Removed ${name ?? "1 person"} from all lists`, async () => {
              await change(() => api.shortlistRestore(saved), null);
            });
          }
        }, undefined),
      addMany: (uids, list) => change<number | null>(() => api.shortlistAddMany(uids, list), null),
      moveMany: (uids, from, to) => change<number | null>(() => api.shortlistMove(uids, from, to), null),
      removeMany: (uids, list) => change<number | null>(() => api.shortlistRemoveMany(uids, list), null),
      restoreEntries: (saved) => change<number | null>(() => api.shortlistRestore(saved), null),
      removeDefault: (uid) => change(async () => void (await api.shortlistSet(uid, null, false)), undefined),
      setDefault: (id) => change(async () => void (await api.shortlistSetDefault(id)), undefined),
      create: (name, uid) =>
        change<number | null>(async () => {
          const id = await api.shortlistCreate(name);
          if (uid !== undefined) await api.shortlistSet(uid, id, true);
          return id;
        }, null),
      rename: (id, name) =>
        change(async () => {
          await api.shortlistRename(id, name);
          return true;
        }, false),
      remove: (id) => change(() => api.shortlistDelete(id), false),
      touch: () => setVersion((v) => v + 1),
    }),
    [lists, entries, members, version, error, change, showUndoToast],
  );
  return (
    <Ctx.Provider value={value}>
      {children}
      {toast &&
        createPortal(
          <div className="sl-undo-toast" role="status" aria-live="polite">
            <span>{toast.text}</span>
            <button
              type="button"
              className="btn sel-undo"
              disabled={undoing}
              onClick={async () => {
                setUndoing(true);
                const run = toast.undo;
                dismissToast();
                try {
                  await run();
                } finally {
                  setUndoing(false);
                }
              }}
            >
              Undo
            </button>
            <button type="button" className="btn quiet icon" onClick={dismissToast} aria-label="Dismiss" title="Dismiss">
              <CloseIcon />
            </button>
          </div>,
          document.body,
        )}
    </Ctx.Provider>
  );
}
