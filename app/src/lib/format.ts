// Display formatting. Pure functions, so they are unit-tested without a window.

/** 1234567 -> "1,234,567". */
export function formatNumber(n: number): string {
  return Math.round(n).toLocaleString("en-GB");
}

/** True when `iso` is a real Gregorian calendar date in `yyyy-mm-dd` form (year >= 1, leap-year aware). */
export function isValidIsoDate(iso: string): boolean {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!m) return false;
  const year = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  if (year < 1 || month < 1 || month > 12 || day < 1) return false;
  const isLeap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
  const maxDay = [31, isLeap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
  return day <= maxDay;
}

/** `yyyy-mm-dd` -> "21 Jun 2030". Anything that is not such a date is returned unchanged. */
export function formatDate(iso: string | null | undefined): string {
  if (!iso) return "unknown";
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m || !isValidIsoDate(m[0])) return iso;
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  return `${Number(m[3])} ${months[Number(m[2]) - 1]} ${m[1]}`;
}

/** `yyyy-mm-dd` -> "Jun 2030", for tight tables. Anything that is not such a date is returned unchanged. */
export function formatMonthYear(iso: string | null | undefined): string {
  const full = formatDate(iso);
  const m = /^\d+ (\w{3} \d{4})$/.exec(full);
  return m ? m[1] : full;
}

/** SQLite's `datetime('now')` is UTC without a zone: "2026-11-10 08:01:33" -> "10 Nov 2026, 08:01 UTC". */
export function formatScanTime(utc: string): string {
  const m = /^(\d{4}-\d{2}-\d{2}) (\d{2}:\d{2})/.exec(utc);
  return m ? `${formatDate(m[1])}, ${m[2]} UTC` : utc;
}

/** Milliseconds -> "52 s" / "1 min 4 s". */
export function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return "unknown";
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
}

/** 666.4 -> "666 MB"; 1536 -> "1.5 GB". */
export function formatSize(mb: number): string {
  return mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${Math.round(mb)} MB`;
}
