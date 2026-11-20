// Display formatting. Pure functions, so they are unit-tested without a window.

/** 1234567 -> "1,234,567". */
export function formatNumber(n: number): string {
  return Math.round(n).toLocaleString("en-GB");
}

/** `yyyy-mm-dd` -> "21 Jun 2030". Anything that is not such a date is returned unchanged. */
export function formatDate(iso: string | null | undefined): string {
  if (!iso) return "unknown";
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return iso;
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const month = months[Number(m[2]) - 1];
  return month ? `${Number(m[3])} ${month} ${m[1]}` : iso;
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
