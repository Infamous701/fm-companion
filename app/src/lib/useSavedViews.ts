import { useCallback, useEffect, useMemo, useState } from "react";
import type { Preset, PresetDef, Sort, Subject } from "../bindings";
import { api } from "./api";
import { useApp } from "./context";
import { isView } from "./views";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

// Cross-instance notification so saving/deleting a view on Shortlists immediately updates mounted Players/Staff views.
const savedViewListeners = new Set<(subject: Subject) => void>();

export function notifySavedViews(subject: Subject): void {
  for (const fn of savedViewListeners) fn(subject);
}

/**
 * Saved views of a list (players, staff): the filters, sort and columns kept together under a name, in the
 * database. `current` is the list as it is; `apply` puts a view on the list. Which one matches the list now is
 * worked out here (`activeId`).
 */
export function useSavedViews(subject: Subject, current: PresetDef, defaultSort: Sort, apply: (def: PresetDef) => void) {
  const { dataVersion } = useApp();
  const [views, setViews] = useState<Preset[]>([]);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    api.presets(subject).then(setViews).catch((e) => setError(message(e)));
  }, [subject]);
  useEffect(() => {
    load();
  }, [load, dataVersion]);
  useEffect(() => {
    const onNotify = (changed: Subject) => {
      if (changed === subject) load();
    };
    savedViewListeners.add(onNotify);
    return () => {
      savedViewListeners.delete(onNotify);
    };
  }, [subject, load]);
  const active = useMemo(() => views.find((v) => isView(v.def, current, defaultSort)) ?? null, [views, current, defaultSort]);
  const save = async (name: string) => {
    setError(null);
    try {
      await api.presetSave(name, subject, current);
      notifySavedViews(subject);
    } catch (e) {
      setError(message(e));
    }
  };
  const remove = (id: number) => {
    setError(null);
    api
      .presetDelete(id)
      .then(() => notifySavedViews(subject))
      .catch((e) => setError(message(e)));
  };
  const applyView = (view: Preset) => {
    setError(null);
    apply(view.def);
    setOpen(false);
  };
  return { views, open, setOpen, error, activeId: active?.id ?? null, save, remove, applyView };
}
