// Columns made from the field list (`field_catalogue`) instead of written by hand: what a field's
// heading, cell and starting width are. Pure; unit-tested.

import type { FieldDef, Value } from "../bindings";
import { t } from "../i18n";
import { formatDate, formatNumber } from "./format";
import { formatHeight, HEIGHT_FIELD } from "./height";
import { isMatchRatingField, isTopRating, matchRating, matchRatingBand, ratingBand, type Band } from "./ratings";
import { formatScore, roleName } from "./roles";
import { jobName } from "./jobs";
import { OUT_FIELD, outText } from "./injury";
import { shortHeading } from "./shortNames";
import { titleCase } from "./titleCase";
import { TRAIT_COLUMN_PREFIX, traitLabel, TRAIT_KEYS, TRAITS_FIELD } from "./traits";

/** Where a trait sits in the picker (unknown keys last). */
const traitOrder = (k: string) => (TRAIT_KEYS.includes(k) ? TRAIT_KEYS.indexOf(k) : TRAIT_KEYS.length);

/** Extra context shown in tooltips on filter labels and column headers. */
export const FIELD_HINTS: Record<string, string> = {
  ca_delta: "CA change from the player's earliest scan in this save to the latest scan",
  value_delta: "Market value change (pounds) from the player's earliest scan in this save to the latest scan",
  forecast_growth:
    "Predicted CA gain over the next 3 seasons (Forecast 3Y − CA), accounting for age, headroom, hidden mentals, and facilities",
  pa_gap: "Raw remaining potential headroom (PA − CA), ignoring age, personality, and club facilities",
};

export function fieldHint(key: string): string | undefined {
  const fallback = FIELD_HINTS[key];
  return fallback ? t(`fm:fieldHints.${key}`, { defaultValue: fallback }) : undefined;
}

/** Whether a field key is a role score (`role.*`, `role_pa.*`, or `role_forecast.*`). */
export const isRoleField = (key: string): boolean => /^(role|role_pa|role_forecast)\./.test(key);

/** Whether a field key is a staff job rating (`job.*`, `job_pa.*`, or `best_job_score`). */
export const isStaffJobField = (key: string): boolean => /^(job|job_pa)\./.test(key) || key === "best_job_score";

/** Attributes, position ratings, role/job scores, willingness and personality values are rated 1-20 and coloured by how good they are (`ratingBand`). */
export const isRated = (key: string): boolean =>
  /^(attr|pos|personality|role|role_pa|role_forecast|job|job_pa|will)\./.test(key) || key === "best_job_score";

/** The column heading: the field's name in Title Case ("Off The Ball", "Gk", "ST", "Ball-Playing Centre-Back"). */
export function headingOf(def: FieldDef): string {
  if (def.key.startsWith("pos.")) return def.label;
  if (def.key.startsWith("attr.")) {
    const attrKey = def.key.slice(5);
    return titleCase(t(`fm:attributes.${attrKey}`, { defaultValue: def.label }));
  }
  if (def.key.startsWith(TRAIT_COLUMN_PREFIX)) {
    return traitLabel(def.key.slice(TRAIT_COLUMN_PREFIX.length));
  }
  if (isRoleField(def.key)) {
    return roleName(def.label);
  }
  if (/^(job|job_pa)\./.test(def.key)) {
    return jobName(def.label);
  }
  return t(`fm:fields.${def.key}`, { defaultValue: titleCase(def.label) });
}

/** A width that fits the heading and the usual values, before the user changes it. */
export function defaultWidthOf(def: FieldDef): number {
  if (def.key.startsWith("attr.")) return shortHeading(def.key) ? 60 : 104;
  if (def.key.startsWith("pos.")) return 64;
  if (isRoleField(def.key)) return 136;
  if (/^(job|job_pa)\./.test(def.key)) return 136;
  if (def.key.startsWith("will.")) return 140;
  if (def.key === "best_job_score") return 110;
  if (/^(season|last)_/.test(def.key)) return 180;
  if (def.key === TRAITS_FIELD) return 320;
  if (def.key.startsWith(TRAIT_COLUMN_PREFIX)) return 130;
  if (def.key === "ca_delta") return 96;
  if (def.key === "value_delta") return 124;
  if (def.key === "forecast_growth") return 116;
  if (def.key === "pa_gap") return 96;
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

/**
 * What a cell shows: the text (empty when the value is missing), the colour band if it is rated, whether it is a
 * 20, and for a yes/no field which of the two it is (shown as a pill).
 */
export interface Shown {
  text: string;
  band: Band | null;
  /** A rating of 20: marked with a pill as well as its colour. */
  top: boolean;
  /** A yes/no value. */
  flag: "yes" | "no" | null;
}

const plain = (text: string): Shown => ({ text, band: null, top: false, flag: null });

export function showValue(def: FieldDef, value: Value | undefined): Shown {
  if (value === undefined || value === null) return plain("");
  if (typeof value === "boolean" && def.key.startsWith(TRAIT_COLUMN_PREFIX)) return value ? { ...plain("✓"), flag: "yes" } : plain("");
  if (typeof value === "boolean") return { ...plain(value ? t("common.yes") : t("common.no")), flag: value ? "yes" : "no" };
  if (typeof value === "number" && def.key === OUT_FIELD) return plain(outText(value));
  if (typeof value === "number" && def.key === HEIGHT_FIELD) return plain(formatHeight(value));
  if (typeof value === "number" && isMatchRatingField(def.key)) return { ...plain(matchRating(value)), band: matchRatingBand(value) };
  if (typeof value === "number") {
    const rated = isRated(def.key);
    const isRole = isRoleField(def.key);
    const isJob = isStaffJobField(def.key);
    const decimal = isRole || isJob;
    const bandVal = decimal ? Math.round(value) : value;
    const isDelta = def.key === "forecast_growth" || def.key === "pa_gap" || def.key === "ca_delta" || def.key === "value_delta";
    const text = decimal
      ? formatScore(value)
      : isDelta && value > 0
        ? `+${formatNumber(value)}`
        : isDelta && value < 0
          ? `−${formatNumber(Math.abs(value))}`
          : formatNumber(value);
    return {
      ...plain(text),
      band: rated ? ratingBand(bandVal) : null,
      top: rated && isTopRating(bandVal),
    };
  }
  // the traits column: the keys he has, named, in the picker's order
  if (typeof value === "string" && def.key === TRAITS_FIELD) {
    return plain(value.split(",").filter(Boolean).sort((x, y) => traitOrder(x) - traitOrder(y)).map(traitLabel).join(", "));
  }
  if (typeof value === "string") return plain(def.kind === "date" ? formatDate(value) : value);
  return plain(value.map((v) => (typeof v === "object" ? "" : String(v))).join(", "));
}

/** The columns to ask the backend for: the shown keys that are not built in, each once. */
export function extraKeys(shown: string[], builtIn: ReadonlySet<string>): string[] {
  return [...new Set(shown.filter((k) => !builtIn.has(k)))];
}
