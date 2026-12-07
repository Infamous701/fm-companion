// Injuries (schema version 28): a player is "injured" until he returns from injury, then "returning" (training again,
// not yet fully fit) until he is fully fit, at the latest scan's in-game date. The database works the stage out (the
// `injury` field: injured, returning or fit); this module words it for tags, tooltips, chips and the search box.

import type { Filter, InjuryView } from "../bindings";
import { formatDate } from "./format";

export const INJURY_FIELD = "injury";

export type InjuryStage = "injured" | "returning" | "fit";
export const STAGES: readonly InjuryStage[] = ["injured", "returning", "fit"];

/** The panel's toggle labels. */
export const STAGE_LABEL: Record<InjuryStage, string> = { injured: "Injured", returning: "Returning", fit: "Fit" };

/** What a row, a depth entry or a profile knows about a player's injury (all null when he is fit). */
export interface InjuryFacts {
  injury: string | null;
  injury_name: string | null;
  injury_return: string | null;
  injury_fit: string | null;
  /** Days until he returns from injury, at the in-game date; null once back in training (absent where not read). */
  injury_days?: number | null;
}

const isStage = (v: unknown): v is InjuryStage => typeof v === "string" && (STAGES as readonly string[]).includes(v);

/** The tag's word: "Injured" or "Returning"; null when fit. */
export function injuryText(i: InjuryFacts): string | null {
  return i.injury === "injured" ? "Injured" : i.injury === "returning" ? "Returning" : null;
}

const plural = (n: number, word: string): string => `${n} ${word}${n === 1 ? "" : "s"}`;
const sentence = (s: string): string => s.charAt(0).toUpperCase() + s.slice(1);

/** How long until he is back, for a tooltip: "5 days", "3 weeks" (from 2 weeks), "4 months" (from 8 weeks; a month is
 *  30 days, rounded); null when not known (no days, or an injury with no date). */
export function outFor(days: number | null | undefined): string | null {
  if (days == null || days <= 0 || days > 3650) return null;
  if (days < 14) return plural(days, "day");
  if (days < 56) return plural(Math.round(days / 7), "week");
  return plural(Math.round(days / 30), "month");
}

/** The tag's tooltip: the injury and how long he is out ("Ruptured Achilles tendon: out for 4 months"; just the name
 *  when the time is not known), or "Back in training after a twisted ankle". The dates are in the profile. */
export function injuryTitle(i: InjuryFacts): string | undefined {
  const name = i.injury_name ?? "an injury";
  if (i.injury === "injured") {
    const out = outFor(i.injury_days);
    return out ? `${sentence(name)}: out for ${out}` : sentence(name);
  }
  // "a twisted ankle", but "ruptured ankle ligaments" (a plural name takes no "a"; "pelvis", "meniscus" are not plural)
  const named = i.injury_name ? (/[^siu]s$/.test(name) ? name : `a ${name}`) : name;
  if (i.injury === "returning") return `Back in training after ${named}`;
  return undefined;
}

/** The stages an `injury` filter lets through (none for no filter or one this module did not make). */
export function filterStages(f: Filter | undefined): Set<InjuryStage> {
  if (!f || f.field !== INJURY_FIELD) return new Set();
  const values = Array.isArray(f.value) ? f.value : [f.value];
  return new Set(values.filter(isStage));
}

/** The filter for the picked stages; null when none (or all three) are picked, which is everyone. */
export function stagesFilter(picked: Set<InjuryStage>): Filter | null {
  if (picked.size === 0 || picked.size === STAGES.length) return null;
  return { field: INJURY_FIELD, op: "in", value: STAGES.filter((s) => picked.has(s)) };
}

/** A search-box word: "injured", "returning", or "!injured" (fit or returning: available); null for any other. */
export function injuryWord(word: string, negate: boolean): InjuryStage[] | null {
  if (word === "injured") return negate ? ["returning", "fit"] : ["injured"];
  if (word === "returning") return negate ? ["injured", "fit"] : ["returning"];
  return null;
}

/** A chip's text for an `injury` filter; null when it is not one. */
export function describeInjury(f: Filter): string | null {
  if (f.field !== INJURY_FIELD) return null;
  const s = filterStages(f);
  const key = STAGES.filter((x) => s.has(x)).join(",");
  const words: Record<string, string> = {
    injured: "Injured",
    returning: "Returning from injury",
    fit: "Fully fit",
    "returning,fit": "Not injured",
    "injured,returning": "Injured or returning",
    "injured,fit": "Not returning from injury",
  };
  return words[key] ?? null;
}

/** The game's treatment code in its words (the Medical Centre's Treatment column); null for codes not named. */
export function treatmentLabel(code: number): string | null {
  switch (code) {
    case 1:
      return "Physio";
    case 2:
      return "Specialist";
    case 8:
      return "Send Home";
    case 16:
      return "Protective Gear";
    case 32:
      return "Club Doctor";
    default:
      return null;
  }
}

/** A profile's injury as the facts a tag needs. */
export function viewFacts(i: InjuryView): InjuryFacts {
  return { injury: i.stage, injury_name: i.name, injury_return: i.return_date, injury_fit: i.fit_date, injury_days: i.days_left };
}

/** A profile's injury line, kept short: "Ruptured Achilles tendon · out for 4 months", or just the name once he is back in
 *  training (the tag beside it says Injured or Returning). */
export function injuryLine(i: InjuryView): string {
  const out = i.stage === "injured" ? outFor(i.days_left) : null;
  return out ? `${sentence(i.name)} · out for ${out}` : sentence(i.name);
}

/** The line's tooltip, with what the line leaves out: "Injured 14 Apr 2026 · back 10 Nov 2026 · fully fit 10 Dec 2026 ·
 *  Specialist" (no "back" date once he is back in training). */
export function injuryDetail(i: InjuryView): string {
  const parts: string[] = [];
  if (i.start_date) parts.push(`Injured ${formatDate(i.start_date)}`);
  if (i.stage === "injured") parts.push(i.return_date ? `back ${formatDate(i.return_date)}` : "return date unknown");
  parts.push(i.fit_date ? `fully fit ${formatDate(i.fit_date)}` : "fully fit date unknown");
  const treatment = treatmentLabel(i.treatment);
  if (treatment) parts.push(treatment);
  return parts.join(" · ");
}

// How long a player is out: `injury_out` is the days until he returns from injury, only while he is injured (none once
// back in training or fit). It is typed in weeks or months only ("out -3w", "out 2m-", "out 1m-3m"; a week is 7 days,
// a month 30); the filter panel has min/max boxes with a Weeks | Months switch.

export const OUT_FIELD = "injury_out";

export type DurationUnit = "w" | "m";
export const UNIT_DAYS: Record<DurationUnit, number> = { w: 7, m: 30 };
/** The switch's short labels (the panel row is narrow) and their tooltips. */
export const UNIT_LABEL: Record<DurationUnit, string> = { w: "Wk", m: "Mo" };
export const UNIT_TITLE: Record<DurationUnit, string> = { w: "Weeks", m: "Months" };

/** A typed time in days: "3w" / "3 weeks", "2m" / "2 months"; null without a unit or for any other unit. */
export function parseDuration(text: string): number | null {
  const m = /^(\d+(?:[.,]\d+)?)\s*(w|wks?|weeks?|m|mos?|months?)$/i.exec(text.trim());
  if (!m) return null;
  const unit = m[2].charAt(0).toLowerCase() as DurationUnit;
  return Math.round(Number(m[1].replace(",", ".")) * UNIT_DAYS[unit]);
}

const oneDecimal = (n: number): number => Math.round(n * 10) / 10;

/** Days read back in weeks or months, for a chip: 14 -> "2 weeks", 90 -> "3 months", 45 -> "1.5 months". */
export function durationWords(days: number): string {
  if (days % 7 === 0 && days % 30 !== 0 && days < 120) return plural(days / 7, "week");
  return plural(oneDecimal(days / 30), "month");
}

/** The unit the panel's boxes start in: weeks when every bound is whole weeks and not whole months, else months. */
export function unitFor(days: number[]): DurationUnit {
  return days.length > 0 && days.every((d) => d % 7 === 0 && d % 30 !== 0) ? "w" : "m";
}

/** Days as a box shows them in a unit: 90 in months -> "3", 30 in weeks -> "4.3". */
export function inUnit(days: number, unit: DurationUnit): string {
  return String(oneDecimal(days / UNIT_DAYS[unit]));
}

/** What the user typed in a box, with the switch's unit added when the text has none ("3" -> "3m"). */
export function withUnit(text: string, unit: DurationUnit): string {
  return /^\s*\d+(?:[.,]\d+)?\s*$/.test(text) ? `${text.trim()}${unit}` : text;
}

/** The "Out for" column: "3 wks" under 8 weeks, then "4 mo"; "Unknown" with no start date (so no return date). */
export function outText(days: number): string {
  if (days > 3650) return "Unknown";
  if (days < 56) return `${Math.max(1, Math.round(days / 7))} wk${Math.round(days / 7) > 1 ? "s" : ""}`;
  return `${Math.round(days / 30)} mo`;
}

/** The bounds an `injury_out` filter list sets (gte = min, lte = max). */
export function outBounds(filters: Filter[]): { min: number | null; max: number | null } {
  const num = (op: string) => {
    const f = filters.find((x) => x.field === OUT_FIELD && x.op === op);
    return f && typeof f.value === "number" ? f.value : null;
  };
  return { min: num("gte"), max: num("lte") };
}

/** Whether days show exactly in a unit, to a tenth (60 days is 2 months but not a whole number of weeks). */
export function fitsUnit(days: number, unit: DurationUnit): boolean {
  return Math.abs(Number(inUnit(days, unit)) * UNIT_DAYS[unit] - days) < 1e-9;
}

/** The filters after the unit switch moves: the boxes keep their numbers and take the new unit (10 months -> 10 weeks). */
export function switchUnit(filters: Filter[], from: DurationUnit, to: DurationUnit): Filter[] {
  if (from === to) return filters;
  return filters.map((f) =>
    f.field === OUT_FIELD && typeof f.value === "number" ? { ...f, value: Math.round(Number(inUnit(f.value, from)) * UNIT_DAYS[to]) } : f,
  );
}
