// The clubs table's columns and which of them are shown. Pure; unit-tested.
import type { Sort } from "../bindings";

export interface ClubColumn {
  key: string;
  label: string;
  /** Pixels; the table is a fixed layout, like the players table. */
  width: number;
  numeric?: boolean;
  /** The useful first click is the biggest first. */
  firstDesc?: boolean;
}

/** Every column, in table order. The club's name is always shown. */
export const CLUB_COLUMNS: readonly ClubColumn[] = [
  { key: "name", label: "Club", width: 262 },
  { key: "nation", label: "Nation", width: 172 },
  { key: "division", label: "Division", width: 242 },
  { key: "reputation", label: "Reputation", width: 120, numeric: true, firstDesc: true },
  { key: "reputation_level", label: "Level", width: 120, firstDesc: true },
  { key: "first_team_players", label: "Players", width: 90, numeric: true, firstDesc: true },
  { key: "first_team_avg_ca", label: "Avg CA", width: 100, numeric: true, firstDesc: true },
  { key: "first_team_avg_pa", label: "Avg PA", width: 100, numeric: true, firstDesc: true },
  { key: "first_team_avg_age", label: "Avg age", width: 95, numeric: true },
  { key: "head_coach", label: "Head coach", width: 200 },
  { key: "captain", label: "Captain", width: 200 },
  { key: "professional_status", label: "Status", width: 150 },
  { key: "balance", label: "Balance", width: 120, numeric: true, firstDesc: true },
  { key: "training_facilities", label: "Training", width: 150, firstDesc: true },
  { key: "youth_facilities", label: "Youth facilities", width: 150, firstDesc: true },
  { key: "academy_coaching", label: "Academy coaching", width: 150, firstDesc: true },
  { key: "youth_recruitment", label: "Youth recruitment", width: 150, firstDesc: true },
];

/** What each column means, for the Columns menu (the headings are short). */
export const CLUB_COLUMN_HINTS: Record<string, string> = {
  reputation_level: "Reputation level, in the game's words (Worldwide ... Obscure)",
  first_team_players: "First-team players",
  first_team_avg_ca: "First team's average current ability",
  first_team_avg_pa: "First team's average potential ability",
  first_team_avg_age: "First team's average age, at the in-game date",
  head_coach: "The first team's head coach",
  captain: "The first team's captain",
  nation: "The club's own nation, as the game shows under its name",
  professional_status: "Professional, semi-professional or amateur",
  balance: "Bank balance, in your currency",
  training_facilities: "Training facilities, in the game's words",
  youth_facilities: "Youth facilities, in the game's words",
  academy_coaching: "Academy coaching, in the game's words",
  youth_recruitment: "Youth recruitment, in the game's words",
};

export const PINNED_CLUB_COLUMN = "name";

/** Shown by default: the club and its first team; the details (status, money, facilities) are ticked in the Columns menu. */
export const DEFAULT_CLUB_SHOWN: readonly string[] = [
  "name",
  "nation",
  "division",
  "reputation",
  "reputation_level",
  "first_team_players",
  "first_team_avg_ca",
  "first_team_avg_pa",
  "first_team_avg_age",
  "head_coach",
];

/** The columns to draw, in table order: the shown ones that exist, and always the name. */
export function shownClubColumns(shown: readonly string[]): ClubColumn[] {
  const on = new Set(shown);
  return CLUB_COLUMNS.filter((c) => c.key === PINNED_CLUB_COLUMN || on.has(c.key));
}

/** Ticking or unticking a column in the Columns menu (the name cannot be hidden). */
export function toggleClubColumn(shown: readonly string[], key: string): string[] {
  if (key === PINNED_CLUB_COLUMN) return [...shown];
  return shown.includes(key) ? shown.filter((k) => k !== key) : [...shown, key];
}

/** A saved choice is a list of strings; unknown keys are harmless (they match no column). */
export const isShownList = (v: unknown): v is string[] => Array.isArray(v) && v.every((k) => typeof k === "string");

/** Best-known clubs first. */
export const CLUB_DEFAULT_SORT: Sort = { field: "reputation", desc: true };

/** The width the table needs, so a narrow window scrolls it instead of squeezing the columns. */
export const clubTableWidth = (columns: readonly ClubColumn[] = CLUB_COLUMNS): number =>
  columns.reduce((sum, c) => sum + c.width, 0);
