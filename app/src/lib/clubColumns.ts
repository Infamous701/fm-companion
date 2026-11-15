// The Club list's fixed columns. Each key is a field of the club catalogue, so a heading sorts by it. Pure; unit-tested.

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

export const CLUB_COLUMNS: readonly ClubColumn[] = [
  { key: "name", label: "Club", width: 240 },
  { key: "division", label: "Division", width: 220 },
  { key: "reputation", label: "Reputation", width: 120, numeric: true, firstDesc: true },
  { key: "first_team_players", label: "Players", width: 90, numeric: true, firstDesc: true },
  { key: "first_team_avg_ca", label: "Avg CA", width: 100, numeric: true, firstDesc: true },
];

/** Best-known clubs first. */
export const CLUB_DEFAULT_SORT: Sort = { field: "reputation", desc: true };

/** The width the table needs, so a narrow window scrolls it instead of squeezing the columns. */
export const clubTableWidth = (columns: readonly ClubColumn[] = CLUB_COLUMNS): number =>
  columns.reduce((sum, c) => sum + c.width, 0);
