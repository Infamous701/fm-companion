// The clubs table's standard columns, the ones shown by default, and its default sort. Any other club field can be a
// column too (from the field list, as on the players and staff tables). Pure; unit-tested.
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

/** The standard columns, in their default order. Each key is a field of the club catalogue. The club's name is always shown. */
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
  { key: "transfer_available", label: "Transfer available", width: 200, numeric: true, firstDesc: true },
  { key: "transfer_budget", label: "Transfer budget", width: 180, numeric: true, firstDesc: true },
  { key: "wage_budget", label: "Wage budget", width: 185, numeric: true, firstDesc: true },
  { key: "wage_payroll", label: "Payroll", width: 140, numeric: true, firstDesc: true },
  { key: "training_facilities", label: "Training", width: 150, firstDesc: true },
  { key: "youth_facilities", label: "Youth facilities", width: 150, firstDesc: true },
  { key: "academy_coaching", label: "Academy coaching", width: 150, firstDesc: true },
  { key: "youth_recruitment", label: "Youth recruitment", width: 150, firstDesc: true },
];

/** Shown by default: the club and its first team; the details (status, money, facilities) are added from the Columns menu. */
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

/** A saved choice is a list of strings; unknown keys are harmless (they match no column). */
export const isShownList = (v: unknown): v is string[] => Array.isArray(v) && v.every((k) => typeof k === "string");

/** Best-known clubs first. */
export const CLUB_DEFAULT_SORT: Sort = { field: "reputation", desc: true };
