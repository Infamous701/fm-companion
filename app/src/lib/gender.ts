// A global choice of whose records every list shows: both, male or female. It is applied as one extra
// condition on the list query (never shown as a chip). It is the only gender control.

import type { Filter } from "../bindings";

export type Gender = "both" | "male" | "female";

export const GENDERS: Record<Gender, string> = { both: "Both", male: "Male", female: "Female" };
export const GENDER_CODES = Object.keys(GENDERS) as Gender[];
export const DEFAULT_GENDER: Gender = "both";

export const isGender = (s: string | null | undefined): s is Gender => s === "both" || s === "male" || s === "female";

/**
 * The filters to send: the user's own, plus the global gender. A leftover gender filter (from before the
 * panel and command bar stopped offering one) is dropped, so the top-bar setting is the only control.
 */
export function withGender(filters: Filter[], gender: Gender): Filter[] {
  const rest = filters.filter((f) => f.field !== "female");
  return gender === "both" ? rest : [...rest, { field: "female", op: "eq", value: gender === "female" }];
}
