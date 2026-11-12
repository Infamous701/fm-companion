// Columns made from the field list (`field_catalogue`) instead of written by hand: what a field's
// heading, cell and starting width are. Pure; unit-tested.

import type { FieldDef, Value } from "../bindings";
import { formatDate, formatNumber } from "./format";
import { shortHeading } from "./shortNames";
import { titleCase } from "./titleCase";

/** Attributes, position ratings and the personality values are rated 1-20 and coloured by how good they are. */
export const isRated = (key: string): boolean => /^(attr|pos|personality)\./.test(key);

/** The colour band of a 1-20 rating, as the profile shows attributes. */
export function ratedBand(v: number): "v1" | "v2" | "v3" | "v4" | "v5" {
  if (v >= 18) return "v5";
  if (v >= 15) return "v4";
  if (v >= 11) return "v3";
  if (v >= 6) return "v2";
  return "v1";
}

/** The column heading: the field's name in Title Case ("Off The Ball", "Gk", "ST"). */
export function headingOf(def: FieldDef): string {
  return def.key.startsWith("pos.") ? def.label : titleCase(def.label);
}

/** A width that fits the heading and the usual values, before the user changes it. */
export function defaultWidthOf(def: FieldDef): number {
  if (def.key.startsWith("attr.")) return shortHeading(def.key) ? 60 : 104;
  if (def.key.startsWith("pos.")) return 64;
  if (def.key.startsWith("personality.")) return 150;
  switch (def.kind) {
    case "number":
      return 120;
    case "bool":
      return 100;
    case "date":
      return 120;
    case "text":
      return 150;
  }
}

/** What a cell shows: the text (empty when the value is missing) and the colour band, if it is rated. */
export interface Shown {
  text: string;
  band: "v1" | "v2" | "v3" | "v4" | "v5" | null;
}

const EMPTY: Shown = { text: "", band: null };

export function showValue(def: FieldDef, value: Value | undefined): Shown {
  if (value === undefined || value === null) return EMPTY;
  if (typeof value === "boolean") return { text: value ? "Yes" : "No", band: null };
  if (typeof value === "number") {
    return { text: formatNumber(value), band: isRated(def.key) ? ratedBand(value) : null };
  }
  if (typeof value === "string") return { text: def.kind === "date" ? formatDate(value) : value, band: null };
  return { text: value.map((v) => (typeof v === "object" ? "" : String(v))).join(", "), band: null };
}

/** The columns to ask the backend for: the shown keys that are not built in, each once. */
export function extraKeys(shown: string[], builtIn: ReadonlySet<string>): string[] {
  return [...new Set(shown.filter((k) => !builtIn.has(k)))];
}
