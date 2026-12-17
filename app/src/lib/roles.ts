// The profile's Best roles card: his top roles over all positions, how to read their scores, and which attributes to
// highlight. Pure; unit-tested. The scores themselves come from fm-store (`roles/fm27.json`, `docs/research.md`).
import type { AtPa, PlayerProfile, PlayerRoles, RoleRating } from "../bindings";
import { t } from "../i18n";
import { ratingBand, type Band } from "./ratings";

/** Localized display name of an FM tactical role (falls back to the English role name). */
export function roleName(name: string): string {
  return t(`fm:roles.${name}`, { defaultValue: name });
}

/** How many roles the card lists. */
export const TOP_ROLES = 5;

/** How a role treats an attribute: counts for it (key, preferable) or against it (unnecessary). */
export type Mark = "key" | "preferable" | "unnecessary";

/** One role at one position. The same role can appear at two positions, so `id` names the pair. */
export interface TopRole {
  id: string;
  position: string;
  /** His rating at the position (1-20). */
  rating: number;
  role: RoleRating;
}

/** The roles to rank: today's, or his roles on the projected attributes when the At PA view is on and exists. */
export function rolesFor(pr: Pick<PlayerProfile, "roles" | "at_pa">, atPa: boolean): PlayerRoles | null {
  return atPa && pr.at_pa?.roles ? pr.at_pa.roles : pr.roles;
}

/**
 * His best `n` role-and-position pairs over every position he is rated 12+ at, best first. The score already counts how
 * familiar he is with the position. Equal scores keep the order fm-store gives (positions best rated first).
 */
export function topRoles(roles: PlayerRoles | null, n: number = TOP_ROLES): TopRole[] {
  if (!roles) return [];
  const all = roles.positions.flatMap((p) =>
    p.roles.map((role) => ({ id: `${p.position}|${role.name}`, position: p.position, rating: p.rating, role })),
  );
  return all.sort((a, b) => b.role.score - a.role.score).slice(0, n);
}

/**
 * The active role in the list shown:
 * - `undefined` (default, nothing explicitly picked yet): the top role (`list[0]`).
 * - `null` (user clicked the active role to clear the highlight): none (`undefined`).
 * - `string`: that role if it is in the list shown, otherwise falls back to the top role (`list[0]`).
 */
export function pickedRole(list: TopRole[], id: string | null | undefined): TopRole | undefined {
  if (id === null) return undefined;
  if (id === undefined) return list[0];
  return list.find((t) => t.id === id) ?? list[0];
}

/** Colour band of a role score: it is a weighted average of 1-20 attributes, so it reads like one. */
export function scoreBand(score: number): Band {
  return ratingBand(Math.round(score));
}

/** Bar length, 0-100: the 1-20 scale. */
export function barPercent(score: number): number {
  return Math.max(0, Math.min(100, ((score - 1) / 19) * 100));
}

/** Formats a 1-20 score with up to 2 decimal places, dropping unnecessary trailing zeros (`20`, `18`, `18.75`, `17.4`). */
export function formatScore(score: number): string {
  const s = score.toFixed(2).replace(/\.?0+$/, "");
  return s === "-0" ? "0" : s;
}

/** "+1.25", "+1", or "−0.4" (a real minus sign); "" when the shown scores are equal. */
export function scoreChange(from: number | undefined, to: number): string {
  if (from === undefined) return "";
  const d = Math.round((to - from) * 100) / 100;
  if (d === 0) return "";
  return d > 0 ? `+${formatScore(d)}` : `−${formatScore(-d)}`;
}

/** Today's score of a role at a position, for the change shown at PA. */
export function scoreNow(now: PlayerRoles | null, position: string, role: string): number | undefined {
  return now?.positions.find((p) => p.position === position)?.roles.find((r) => r.name === role)?.score;
}

/** Attribute key to how the role treats it. An attribute is in one list only. */
export function marksFor(role: RoleRating | undefined): Map<string, Mark> {
  const m = new Map<string, Mark>();
  if (!role) return m;
  for (const k of role.unnecessary) m.set(k, "unnecessary");
  for (const k of role.preferable) m.set(k, "preferable");
  for (const k of role.key) m.set(k, "key");
  return m;
}

/** What the At PA projection was based on, short: "AMC (Free Role)", or "AMC" when no role chose the position. */
export function basisShort(atPa: Pick<AtPa, "position" | "based_on">): string {
  return `${atPa.position}${atPa.based_on ? ` (${roleName(atPa.based_on.name)})` : ""}`;
}
