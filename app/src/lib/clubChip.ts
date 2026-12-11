// The club chip at the right of the top bar: which career the app is showing (the club, or the manager between jobs,
// and the in-game date), and the card it opens (`components/ClubChip.tsx`).
import type { ScanInfo } from "../bindings";
import { formatDate, formatDuration, formatScanTime } from "./format";
import { saveStorage } from "./saveLabel";

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/** `yyyy-mm-dd` -> "Mon 20 Jul 2026", the way FM shows its date; `null` for anything else. */
export function gameDay(iso: string | null | undefined): string | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso ?? "");
  if (!m) return null;
  const date = formatDate(iso);
  if (date === iso) return null;
  const day = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]))).getUTCDay();
  return `${DAYS[day]} ${date}`;
}

export interface ChipText {
  /** The club, or the manager when he has none. */
  title: string;
  /** After the title: "Mon 20 Jul 2026", or "No club · Mon 20 Jul 2036". */
  detail: string | null;
  hasClub: boolean;
}

/** What the chip says; `null` before the first scan (the database button stands in for it then). */
export function chipText(scan: ScanInfo | null | undefined): ChipText | null {
  if (!scan) return null;
  const day = gameDay(scan.game_date);
  const club = scan.my_club?.trim();
  if (club) return { title: club, detail: day, hasClub: true };
  const manager = scan.manager_name.trim();
  return { title: manager || "No club", detail: [manager ? "No club" : null, day].filter(Boolean).join(" · ") || null, hasClub: false };
}

/** The chip's tooltip: what it is and what a click does. */
export function chipTitle(t: ChipText): string {
  const what = [t.title, t.detail].filter(Boolean).join(" · ");
  return `${what}. Click for the save, the game and the last scan.`;
}

export interface CardRow {
  label: string;
  value: string;
  /** A note after the value, in a quieter colour. */
  note?: string;
  tone?: "ok" | "warn";
}

/** The card's facts: manager, save, in-game date, game and layout, last scan, what it could not read. */
export function cardRows(scan: ScanInfo): CardRow[] {
  const rows: CardRow[] = [];
  const manager = scan.manager_name.trim();
  if (manager) rows.push({ label: "Manager", value: manager });
  const save = scan.save_name?.trim();
  const storage = saveStorage(scan);
  if (save) rows.push({ label: "Save", value: save, note: storage ?? undefined });
  rows.push({ label: "In-game date", value: gameDay(scan.game_date) ?? "Unknown" });
  rows.push({
    label: "Game",
    value: `${scan.game} ${scan.game_version}`.trim(),
    note: scan.layout_verified ? "checked" : "not checked with this version",
    tone: scan.layout_verified ? "ok" : "warn",
  });
  rows.push({
    label: "Last scan",
    value: formatScanTime(scan.scanned_at),
    note: scan.duration_ms != null ? `took ${formatDuration(scan.duration_ms)}` : undefined,
  });
  if (scan.warnings.length > 0) {
    const n = scan.warnings.length;
    rows.push({ label: "Not read", value: `${n} ${n === 1 ? "thing" : "things"}`, note: "see Database details", tone: "warn" });
  }
  return rows;
}
