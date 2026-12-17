// Display formatting. Pure functions, so they are unit-tested without a window.

import { currentIntlLocale, t } from "../i18n";

const FALLBACK_MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function shortMonths(): string[] {
  const arr = t("format.monthsShort", { returnObjects: true });
  return Array.isArray(arr) && arr.length === 12 ? (arr as string[]) : FALLBACK_MONTHS;
}

/** 1234567 -> "1,234,567" (locale-grouped). */
export function formatNumber(n: number): string {
  return Math.round(n).toLocaleString(currentIntlLocale());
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
  if (!iso) return t("common.unknown");
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m || !isValidIsoDate(m[0])) return iso;
  const months = shortMonths();
  return t("format.date", { day: Number(m[3]), month: months[Number(m[2]) - 1], year: m[1] });
}

/** `yyyy-mm-dd` -> "Jun 2030", for tight tables. Anything that is not such a date is returned unchanged. */
export function formatMonthYear(iso: string | null | undefined): string {
  if (!iso) return t("common.unknown");
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m || !isValidIsoDate(m[0])) return iso;
  const months = shortMonths();
  return t("format.monthYear", { month: months[Number(m[2]) - 1], year: m[1] });
}

/** SQLite's `datetime('now')` is UTC without a zone: "2026-11-10 08:01:33" -> "10 Nov 2026, 08:01 UTC". */
export function formatScanTime(utc: string): string {
  const m = /^(\d{4}-\d{2}-\d{2}) (\d{2}:\d{2})/.exec(utc);
  return m ? t("format.scanTime", { date: formatDate(m[1]), time: m[2] }) : utc;
}

/** Milliseconds -> "52 s" / "1 min 4 s". */
export function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return t("common.unknown");
  const s = Math.round(ms / 1000);
  return s < 60
    ? t("format.durationSeconds", { s })
    : t("format.durationMinutesSeconds", { m: Math.floor(s / 60), s: s % 60 });
}

/** 666.4 -> "666 MB"; 1536 -> "1.5 GB". */
export function formatSize(mb: number): string {
  return mb >= 1024
    ? t("format.sizeGb", { gb: (mb / 1024).toFixed(1) })
    : t("format.sizeMb", { mb: Math.round(mb) });
}
