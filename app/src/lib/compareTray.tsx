// The compare tray, shared by every screen: who has been picked (from a profile or a squad), and whether the
// comparison of them is open. Kept in memory only: it is a scratch space for the session, not a saved list.

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "./api";
import { useApp } from "./context";
import { toggledInTray, type TrayItem } from "./tray";

interface TrayValue {
  items: readonly TrayItem[];
  /** Puts the person in, or takes them out when already there (nothing when the tray is full or holds the other kind). */
  toggle: (item: TrayItem) => void;
  remove: (uid: number) => void;
  clear: () => void;
  /** Whether the comparison of the tray is showing. */
  open: boolean;
  setOpen: (open: boolean) => void;
}

const Ctx = createContext<TrayValue>({ items: [], toggle: () => {}, remove: () => {}, clear: () => {}, open: false, setOpen: () => {} });

export const useCompareTray = (): TrayValue => useContext(Ctx);

export function CompareTrayProvider({ children }: { children: ReactNode }) {
  const { dataVersion } = useApp();
  const [items, setItems] = useState<readonly TrayItem[]>([]);
  const [open, setOpenState] = useState(false);
  const lastSaveId = useRef<number | null | undefined>(undefined);
  // clear the tray when the database switches to a different save (keep it across same-save rescans)
  useEffect(() => {
    let cancelled = false;
    api
      .summary()
      .then((s) => {
        if (cancelled) return;
        const next = s.summary.latest_scan?.save_id ?? null;
        if (lastSaveId.current !== undefined && lastSaveId.current !== next) {
          setItems([]);
          setOpenState(false);
        }
        lastSaveId.current = next;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [dataVersion]);
  const toggle = useCallback((item: TrayItem) => setItems((cur) => toggledInTray(cur, item)), []);
  const remove = useCallback((uid: number) => setItems((cur) => cur.filter((i) => i.uid !== uid)), []);
  const clear = useCallback(() => {
    setItems([]);
    setOpenState(false);
  }, []);
  const setOpen = useCallback((o: boolean) => setOpenState(o), []);
  const value = useMemo(() => ({ items, toggle, remove, clear, open, setOpen }), [items, toggle, remove, clear, open, setOpen]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
