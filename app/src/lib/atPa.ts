// "If he reaches his PA": the profile's projected attributes (fm-store `potential`, docs/potential.md).
import type { PlayerProfile, ProjectedValue } from "../bindings";
import { loadJson, saveJson } from "./persist";
import { basisShort } from "./roles";

/** Below this much room between CA and PA the projection barely differs from today: say "at his ceiling". */
export const MIN_HEADROOM = 3;

export type AtPaState = "available" | "ceiling" | "none";

/** What the profile can offer: the projection, an "at his ceiling" note, or nothing (no model for him). */
export function atPaState(pr: Pick<PlayerProfile, "ca" | "pa" | "at_pa">): AtPaState {
  if (pr.pa - pr.ca < MIN_HEADROOM) return "ceiling";
  return pr.at_pa && pr.at_pa.attributes.length > 0 ? "available" : "none";
}

export function projectionMap(pr: Pick<PlayerProfile, "at_pa">): Map<string, ProjectedValue> {
  return new Map((pr.at_pa?.attributes ?? []).map((p) => [p.name, p]));
}

/** The tooltip on the CA segment of the switch. */
export const CA_TITLE = "Current ability";

/**
 * The tooltip on the PA segment, like the CA one: "Potential ability", and what the projection is based on when there
 * is one. The same for every player, including those at their ceiling (the segment is not greyed out for them).
 */
export function paTitle(pr: Pick<PlayerProfile, "at_pa">): string {
  return pr.at_pa ? `Potential ability: projected as ${basisShort(pr.at_pa)}.` : "Potential ability.";
}

export function forecastTitle(pr: Pick<PlayerProfile, "at_forecast"> & { person: { age: number | null } }): string {
  const f = pr.at_forecast;
  if (!f) return "3-year forecast.";
  const agePart = pr.person.age != null ? ` (age ${pr.person.age + 3})` : "";
  return `3-year forecast${agePart}: projected as ${basisShort(f)}.`;
}

/** "+5", "−2" (a real minus sign), or "" when unchanged. */
export function gainText(now: number, projected: number): string {
  const d = projected - now;
  if (d === 0) return "";
  return d > 0 ? `+${d}` : `−${-d}`;
}

/** The tooltip on a projected value. */
export function projectedTitle(now: number, p: ProjectedValue, mode: "pa" | "forecast" = "pa"): string {
  if (p.fixed) return `${now} now; does not change with development`;
  const base = mode === "forecast" ? `${now} now; about ${p.value} in 3 years` : `${now} now; about ${p.value} if they reach their PA`;
  return p.uncertain
    ? `${base}. Uncertain: this one changes with personality and events, so the estimate is off by 2-3 on average`
    : `${base} (give or take about 1.5)`;
}

export type AttrView = "now" | "forecast" | "pa";
const KEY = "profile.attrView";
const isView = (v: unknown): v is AttrView => v === "now" || v === "forecast" || v === "pa";

export function loadAttrView(): AttrView {
  return loadJson<AttrView>(KEY, "now", isView);
}

export function saveAttrView(v: AttrView): void {
  saveJson(KEY, v);
}
