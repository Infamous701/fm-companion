// App updates: one shared state for the banner and Settings > Help & About, the words they show, and whether to check
// when the app starts (a per-viewer choice in local storage). The checking and installing are the Rust commands
// `update_check` / `update_install` (app/src-tauri/src/updater.rs); this file only keeps the state. Unit-tested.

import { useSyncExternalStore } from "react";
import type { UpdateInfo, UpdateProgress } from "../bindings";
import { loadJson, saveJson } from "./persist";

export type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "current" }
  | { kind: "available"; info: UpdateInfo }
  | { kind: "installing"; info: UpdateInfo; progress: UpdateProgress | null }
  | { kind: "error"; message: string; info?: UpdateInfo };

/** What the store needs from the app: the two commands. Tests pass fakes. */
export interface UpdateBackend {
  check: () => Promise<UpdateInfo | null>;
  install: () => Promise<boolean>;
}

const AUTO_KEY = "updates.auto";

/** Whether to look for an update when the app starts (on unless turned off). */
export function loadAutoCheck(): boolean {
  return loadJson<boolean>(AUTO_KEY, true, (v): v is boolean => typeof v === "boolean");
}

export function saveAutoCheck(on: boolean): void {
  saveJson(AUTO_KEY, on);
}

/** A check at start-up only in a built app with the setting on: a development run has nothing to update to. */
export function shouldCheckAtStart(dev: boolean, auto: boolean): boolean {
  return !dev && auto;
}

/** The download's progress as a whole percentage, or null when the size is unknown. */
export function percent(p: UpdateProgress | null): number | null {
  if (!p || !p.total || p.total <= 0) return null;
  return Math.max(0, Math.min(100, Math.round((p.downloaded / p.total) * 100)));
}

/** The line under "Check for updates" in Settings. */
export function statusText(s: UpdateState): string {
  switch (s.kind) {
    case "idle":
      return "Looks for a newer version on the website.";
    case "checking":
      return "Checking…";
    case "current":
      return "You have the newest version.";
    case "available":
      return `Version ${s.info.version} is available (you have ${s.info.current_version}).`;
    case "installing": {
      const pct = percent(s.progress);
      return pct === null ? `Downloading version ${s.info.version}…` : `Downloading version ${s.info.version}… ${pct}%`;
    }
    case "error":
      // The technical reason is in app.log (the commands log it); the person gets a plain sentence.
      return s.info
        ? "The update could not be installed. Try again, or download it from the website."
        : "Could not reach the website. Try again later.";
  }
}

/** Whether the banner over the screens shows: a version on offer (not put off with Later), installing, or a failed install. */
export function bannerShows(s: UpdateState, dismissed: string | null): boolean {
  if (s.kind === "available") return s.info.version !== dismissed;
  return s.kind === "installing" || (s.kind === "error" && s.info !== undefined);
}

const URL_ONLY_LINE = /^(?:what['’]s new:\s*)?https?:\/\/\S+$/i;

/**
 * Extracts readable highlight lines from an updater manifest's `notes` string, dropping blank lines and
 * standalone changelog URL lines (e.g. `"What's new: https://..."`). Leading bullet markers (`-`, `*`, `•`) are stripped.
 */
export function parseReleaseNotes(raw: string | null | undefined): string[] {
  if (!raw) return [];
  const out: string[] = [];
  for (const line of raw.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || URL_ONLY_LINE.test(trimmed)) continue;
    const cleaned = trimmed.replace(/^[-*•]\s+/, "").trim();
    if (cleaned && !URL_ONLY_LINE.test(cleaned)) out.push(cleaned);
  }
  return out;
}

/** The shared update state, with the actions that change it. */
export function createUpdateStore(backend: UpdateBackend) {
  let state: UpdateState = { kind: "idle" };
  /** The version put off with Later; until the app restarts, the banner leaves it alone. */
  let dismissed: string | null = null;
  const listeners = new Set<() => void>();
  const set = (next: UpdateState) => {
    state = next;
    for (const l of listeners) l();
  };
  return {
    get: () => state,
    dismissed: () => dismissed,
    subscribe(l: () => void) {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    /** Looks for a newer version; `quiet` (the start-up check) keeps a failure out of sight. */
    async check(quiet = false) {
      if (state.kind === "checking" || state.kind === "installing") return;
      set({ kind: "checking" });
      try {
        const info = await backend.check();
        set(info ? { kind: "available", info } : { kind: "current" });
      } catch (e) {
        set(quiet ? { kind: "idle" } : { kind: "error", message: e instanceof Error ? e.message : String(e) });
      }
    },
    /** Downloads and installs the version on offer; on success the app closes and the new version starts. */
    async install() {
      if (state.kind !== "available" && !(state.kind === "error" && state.info)) return;
      const info = state.info!;
      set({ kind: "installing", info, progress: null });
      try {
        const installed = await backend.install();
        if (!installed) set({ kind: "current" });
      } catch (e) {
        set({ kind: "error", message: e instanceof Error ? e.message : String(e), info });
      }
    },
    progress(p: UpdateProgress) {
      if (state.kind === "installing") set({ ...state, progress: p });
    },
    /** Later: hide the banner for this version until the app restarts (Settings still offers it). */
    dismiss() {
      if (state.kind === "available") {
        dismissed = state.info.version;
        for (const l of listeners) l();
      } else if (state.kind === "error" && state.info) {
        // a failed install: offer the version again in Settings, out of the banner
        dismissed = state.info.version;
        set({ kind: "available", info: state.info });
      }
    },
  };
}

export type UpdateStore = ReturnType<typeof createUpdateStore>;

/** The store's state in a component, kept current. */
export function useUpdateState(store: UpdateStore): { state: UpdateState; dismissed: string | null } {
  const state = useSyncExternalStore(store.subscribe, store.get);
  const dismissed = useSyncExternalStore(store.subscribe, store.dismissed);
  return { state, dismissed };
}
