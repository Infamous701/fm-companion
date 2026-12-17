// "Listed for": the transfer and loan flags as one field. The database has a derived field `listing` with
// four values: none, transfer, loan, both (both flags set). The sheet shows three toggles, Transfer, Loan
// and Not listed, and any combination of them is "listing is one of ...". Pure, so it is unit-tested.

import type { Filter } from "../bindings";
import { t } from "../i18n";

export type Toggle = "transfer" | "loan" | "none";

export const LISTING_FIELD = "listing";

export const TOGGLE_LABEL: Record<Toggle, string> = {
  transfer: "Transfer",
  loan: "Loan",
  none: "Not listed",
};

export function toggleLabel(toggle: Toggle): string {
  return t(`fm:listing.${toggle}`, { defaultValue: TOGGLE_LABEL[toggle] });
}

/** The values of `listing` each toggle stands for. A player listed for both counts under either. */
const VALUES: Record<Toggle, string[]> = {
  transfer: ["transfer", "both"],
  loan: ["loan", "both"],
  none: ["none"],
};

const ORDER: string[] = ["none", "transfer", "loan", "both"];

/** The filter for a set of toggles; `null` for none or all three (both mean "any player"). */
export function togglesToFilter(picked: Set<Toggle>): Filter | null {
  if (picked.size === 0 || picked.size === 3) return null;
  const values = new Set<string>();
  for (const t of picked) for (const v of VALUES[t]) values.add(v);
  return { field: LISTING_FIELD, op: "in", value: ORDER.filter((v) => values.has(v)) };
}

/** The values a filter on `listing` matches, or `null` if it is not a filter this module understands. */
export function listingValues(f: Filter): string[] | null {
  if (f.field !== LISTING_FIELD) return null;
  if (f.op === "eq" && typeof f.value === "string") return [f.value.toLowerCase()];
  if (f.op === "in" && Array.isArray(f.value)) return f.value.map((v) => String(v).toLowerCase());
  return null;
}

/** Which toggles show as pressed for a filter. */
export function filterToToggles(f: Filter | undefined): Set<Toggle> {
  const values = f ? listingValues(f) : null;
  const out = new Set<Toggle>();
  if (!values) return out;
  if (values.includes("transfer")) out.add("transfer");
  if (values.includes("loan")) out.add("loan");
  if (values.includes("none")) out.add("none");
  return out;
}

/** The chip text: "Listed for: Transfer, Loan". */
export function describeListing(values: string[]): string {
  const has = (v: string) => values.includes(v);
  if (has("transfer") && has("loan") && has("none")) return t("fm:listing.anything");
  const parts: string[] = [];
  if (has("transfer")) parts.push(toggleLabel("transfer"));
  if (has("loan")) parts.push(toggleLabel("loan"));
  if (has("none")) parts.push(toggleLabel("none"));
  // only "both" is left: listed for transfer and loan at once
  if (parts.length === 0 && has("both")) return t("fm:listing.transferAndLoan");
  return t("fm:listing.prefix", { parts: parts.join(", ") });
}

/**
 * The values for the words of a command ("transfer", "loan,none", "either", ...); `null` plus the
 * words it did not understand if any is unknown.
 */
export function wordsToValues(words: string[]): { values: string[] } | { unknown: string[] } {
  const values = new Set<string>();
  const unknown: string[] = [];
  for (const raw of words) {
    const w = raw.trim().toLowerCase();
    if (w === "") continue;
    if (["transfer", "transfers"].includes(w)) VALUES.transfer.forEach((v) => values.add(v));
    else if (["loan", "loans"].includes(w)) VALUES.loan.forEach((v) => values.add(v));
    else if (["none", "no", "not", "unlisted", "false"].includes(w)) values.add("none");
    else if (w === "both") values.add("both");
    else if (["either", "any", "yes", "true", "listed"].includes(w)) ["transfer", "loan", "both"].forEach((v) => values.add(v));
    else unknown.push(raw.trim());
  }
  if (unknown.length > 0) return { unknown };
  return { values: ORDER.filter((v) => values.has(v)) };
}

/** Whether a word is one the listing field understands (to tell a value from the next field). */
export const isListingWord = (w: string): boolean => "values" in wordsToValues(w.split(","));

/**
 * "loan" and "transfer" on their own: listed for that. Negated, listed for everything but that ("!loan" is
 * not listed for loan, which includes players listed for transfer only). `null` for any other word.
 */
export function standaloneListing(word: string, negate: boolean): string[] | null {
  const kind = ["loan", "loans"].includes(word) ? "loan" : ["transfer", "transfers"].includes(word) ? "transfer" : null;
  if (!kind) return null;
  if (!negate) return VALUES[kind];
  const without = kind === "loan" ? ["none", "transfer"] : ["none", "loan"];
  return ORDER.filter((v) => without.includes(v));
}
