// Small per-viewer conveniences (theme, columns, filters) kept in the webview's local storage.
// Storage can be missing or throw (private windows, cleared data), so every access is wrapped and the
// app must work without it.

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
}
