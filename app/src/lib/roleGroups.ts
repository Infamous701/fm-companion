// Grouping in-possession role fields by pitch line (GK / Def / Mid / Att) for the Roles filter section.
// Pure; unit-tested.

import type { FieldDef, Filter } from "../bindings";
import { positionGroup } from "./ratings";

export type RoleLine = "gk" | "def" | "mid" | "att";

export const ROLE_LINES: readonly { id: RoleLine; label: string }[] = [
  { id: "gk", label: "GK" },
  { id: "def", label: "Def" },
  { id: "mid", label: "Mid" },
  { id: "att", label: "Att" },
];

/** In-possession role names offered on each pitch line (mirrors `roles/fm27.json`). */
const LINE_ROLES: Record<RoleLine, readonly string[]> = {
  gk: ["Goalkeeper", "Ball-Playing Goalkeeper", "No-Nonsense Goalkeeper"],
  def: [
    "Centre-Back",
    "Ball-Playing Centre-Back",
    "No-Nonsense Centre-Back",
    "Wide Centre-Back",
    "Advanced Centre-Back",
    "Overlapping Centre-Back",
    "Full-Back",
    "Inside Full-Back",
    "Wing-Back",
    "Inside Wing-Back",
    "Advanced Wing-Back",
    "Playmaking Wing-Back",
  ],
  mid: [
    "Defensive Midfielder",
    "Deep-Lying Playmaker",
    "Half-Back",
    "Box-to-Box Midfielder",
    "Box-to-Box Playmaker",
    "Central Midfielder",
    "Advanced Playmaker",
    "Midfield Playmaker",
    "Wide Central Midfielder",
    "Channel Midfielder",
    "Attacking Midfielder",
    "Wide Midfielder",
    "Winger",
    "Inside Winger",
    "Playmaking Winger",
  ],
  att: [
    "Attacking Midfielder",
    "Advanced Playmaker",
    "Channel Midfielder",
    "Free Role",
    "Second Striker",
    "Winger",
    "Inside Winger",
    "Playmaking Winger",
    "Inside Forward",
    "Wide Forward",
    "Centre Forward",
    "Channel Forward",
    "Deep-Lying Forward",
    "False Nine",
    "Poacher",
    "Target Forward",
  ],
};

/** Exact in-possession role names offered at each of the 14 pitch positions (from `roles/fm27.json`). */
export const POSITION_ROLES: Record<string, readonly string[]> = {
  GK: ["Goalkeeper", "Ball-Playing Goalkeeper", "No-Nonsense Goalkeeper"],
  DL: ["Full-Back", "Inside Full-Back", "Inside Wing-Back", "Playmaking Wing-Back", "Wing-Back"],
  DC: ["Centre-Back", "Ball-Playing Centre-Back", "No-Nonsense Centre-Back", "Wide Centre-Back", "Advanced Centre-Back", "Overlapping Centre-Back"],
  DR: ["Full-Back", "Inside Full-Back", "Inside Wing-Back", "Playmaking Wing-Back", "Wing-Back"],
  WBL: ["Inside Wing-Back", "Playmaking Wing-Back", "Wing-Back", "Advanced Wing-Back"],
  WBR: ["Inside Wing-Back", "Playmaking Wing-Back", "Wing-Back", "Advanced Wing-Back"],
  DM: ["Defensive Midfielder", "Box-to-Box Midfielder", "Box-to-Box Playmaker", "Deep-Lying Playmaker", "Half-Back"],
  ML: ["Wide Midfielder", "Inside Winger", "Playmaking Winger", "Winger"],
  MC: ["Central Midfielder", "Advanced Playmaker", "Midfield Playmaker", "Wide Central Midfielder", "Attacking Midfielder", "Channel Midfielder"],
  MR: ["Wide Midfielder", "Inside Winger", "Playmaking Winger", "Winger"],
  AML: ["Inside Winger", "Playmaking Winger", "Winger", "Wide Forward", "Inside Forward"],
  AMC: ["Advanced Playmaker", "Attacking Midfielder", "Channel Midfielder", "Free Role", "Second Striker"],
  AMR: ["Inside Winger", "Playmaking Winger", "Winger", "Wide Forward", "Inside Forward"],
  ST: ["Centre Forward", "Channel Forward", "Deep-Lying Forward", "False Nine", "Poacher", "Target Forward"],
};

/** The role fields from `defs` offered at any of `positions`, deduplicated in definition order. */
export function rolesForPositions(defs: readonly FieldDef[], positions: ReadonlySet<string>): FieldDef[] {
  if (positions.size === 0) return [];
  const allowed = new Set<string>();
  for (const p of positions) {
    for (const name of POSITION_ROLES[p] ?? []) allowed.add(name);
  }
  return defs.filter((d) => allowed.has(d.label.replace(/ \((PA|3Y)\)$/, "")));
}

/** The role fields from `defs` belonging to `line`, in pitch-group order. */
export function rolesForLine(defs: readonly FieldDef[], line: RoleLine): FieldDef[] {
  const byLabel = new Map(defs.map((d) => [d.label, d]));
  const picked: FieldDef[] = [];
  for (const name of LINE_ROLES[line]) {
    const d = byLabel.get(name);
    if (d) picked.push(d);
  }
  return picked;
}

/** Pitch line hinted by an active `best_position` or `pos.<POS>` filter, if any. */
export function preferredRoleLine(filters: readonly Filter[]): RoleLine | null {
  for (const f of filters) {
    if (f.field === "best_position") {
      const pos = typeof f.value === "string" ? f.value : Array.isArray(f.value) && typeof f.value[0] === "string" ? f.value[0] : null;
      if (pos) return positionGroup(pos);
    }
    if (f.field.startsWith("pos.")) {
      return positionGroup(f.field.slice(4));
    }
  }
  return null;
}
