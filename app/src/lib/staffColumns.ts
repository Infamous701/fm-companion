// The Staff list's fixed columns. Each key is a field of the staff catalogue, so a heading sorts by it. Pure; unit-tested.

import type { Sort } from "../bindings";

export interface StaffColumn {
  key: string;
  label: string;
  /** Pixels; the table is a fixed layout, like the players table. */
  width: number;
  numeric?: boolean;
  /** The useful first click is the biggest first. */
  firstDesc?: boolean;
}

export const STAFF_COLUMNS: readonly StaffColumn[] = [
  { key: "name", label: "Name", width: 249 },
  { key: "age", label: "Age", width: 60, numeric: true },
  // the game's gender flag; sorts men first (the stored value is "is female")
  { key: "female", label: "Gender", width: 90 },
  { key: "nation", label: "Nation", width: 147 },
  { key: "club", label: "Club", width: 212 },
  { key: "division", label: "Division", width: 192 },
  { key: "job_type", label: "Job", width: 140 },
  // the job the person wants most (the highest of the game's job preferences), which may differ from the contract's
  { key: "preferred_job", label: "Preferred job", width: 160 },
  { key: "ca", label: "CA", width: 100, numeric: true, firstDesc: true },
  { key: "pa", label: "PA", width: 100, numeric: true, firstDesc: true },
  { key: "wage", label: "Wage", width: 100, numeric: true, firstDesc: true },
  { key: "expires", label: "Expires", width: 105 },
];

/** Best staff first. */
export const STAFF_DEFAULT_SORT: Sort = { field: "ca", desc: true };

/** The width the table needs, so a narrow window scrolls it instead of squeezing the columns. */
export const staffTableWidth = (columns: readonly StaffColumn[] = STAFF_COLUMNS): number =>
  columns.reduce((sum, c) => sum + c.width, 0);
