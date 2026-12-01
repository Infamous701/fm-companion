// Small per-viewer conveniences (theme, columns, filters) kept in the webview's local storage.
// Storage can be missing or throw (private windows, cleared data), so every access is wrapped and the
// app must work without it.

const listeners = new Map<string, Set<(value: unknown) => void>>();

export function loadJson<T>(key: string, fallback: T, valid: (v: unknown) => v is T): T {
  try {
    const raw = window.localStorage.getItem(`fmc.${key}`);
    if (raw === null) return fallback;
    const v: unknown = JSON.parse(raw);
    return valid(v) ? v : fallback;
  } catch {
    return fallback;
  }
}

export function saveJson(key: string, value: unknown): void {
  try {
    window.localStorage.setItem(`fmc.${key}`, JSON.stringify(value));
  } catch {
    /* not saved: it applies for this session */
  }
  const set = listeners.get(key);
  if (set) {
    for (const fn of set) fn(value);
  }
}

/** Subscribes to in-tab writes via `saveJson(key, ...)` so mounted screens stay in sync. */
export function subscribeJson<T>(key: string, valid: (v: unknown) => v is T, onChange: (value: T) => void): () => void {
  let set = listeners.get(key);
  if (!set) {
    set = new Set();
    listeners.set(key, set);
  }
  const wrapped = (value: unknown) => {
    if (valid(value)) onChange(value);
  };
  set.add(wrapped);
  return () => {
    set?.delete(wrapped);
    if (set && set.size === 0) listeners.delete(key);
  };
}
