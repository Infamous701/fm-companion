// The save's shortlists, shared by every screen: the lists, who is on each, and the changes. Read once and again after
// every change and every new scan; `version` goes up each time, so a list filtered by a shortlist reads again.

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Shortlist } from "../bindings";
import { api } from "./api";
import { useApp } from "./context";
import { membership } from "./shortlist";

interface ShortlistsValue {
  /** The save's lists, oldest first (the first is the default list). */
  lists: Shortlist[];
  /** The lists a person is on, oldest first; empty when on none. */
  listsOf: (uid: number) => readonly number[];
  /** Deduplicated count of unique people across all shortlists in this save. */
  totalUnique: number;
  /** Goes up after every change, so screens showing a shortlist read it again. */
  version: number;
  /** The last change that failed, in words; cleared by the next change that works. */
  error: string | null;
  /** On the default list (made as "Shortlist" when there is none yet). */
  addDefault: (uid: number) => Promise<void>;
  set: (uid: number, list: number, on: boolean) => Promise<void>;
  /** Off every list. */
  clear: (uid: number) => Promise<void>;
  /** Several people at once. Each gives how many changed (new on the list, moved, entries removed), or null if it failed. */
  addMany: (uids: number[], list: number) => Promise<number | null>;
  moveMany: (uids: number[], from: number, to: number) => Promise<number | null>;
  /** Off one list, or with null off every list. */
  removeMany: (uids: number[], list: number | null) => Promise<number | null>;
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
  totalUnique: 0,
  version: 0,
  error: null,
  addDefault: async () => {},
  set: async () => {},
  clear: async () => {},
  addMany: async () => null,
  moveMany: async () => null,
  removeMany: async () => null,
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
  const [members, setMembers] = useState<Map<number, number[]>>(new Map());
  const [version, setVersion] = useState(0);
  const [error, setError] = useState<string | null>(null);
  // only the latest read is kept (a slow earlier one must not overwrite a newer answer)
  const reads = useRef(0);

  const reload = useCallback(async () => {
    const n = ++reads.current;
    try {
      const [l, e] = await Promise.all([api.shortlists(), api.shortlistEntries()]);
      if (n !== reads.current) return;
      setLists(l);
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
      totalUnique: members.size,
      version,
      error,
      addDefault: (uid) => change(async () => void (await api.shortlistSet(uid, null, true)), undefined),
      set: (uid, list, on) => change(async () => void (await api.shortlistSet(uid, list, on)), undefined),
      clear: (uid) => change(async () => void (await api.shortlistClear(uid)), undefined),
      addMany: (uids, list) => change<number | null>(() => api.shortlistAddMany(uids, list), null),
      moveMany: (uids, from, to) => change<number | null>(() => api.shortlistMove(uids, from, to), null),
      removeMany: (uids, list) => change<number | null>(() => api.shortlistRemoveMany(uids, list), null),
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
    [lists, members, version, error, change],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
