// Short names for a team's `team_type`, for the club profile's team buttons. Pure; unit-tested.
//
// FM's own names for the codes are not decoded. These are read off the divisions each code's teams play in
// (a full FM27 scan, 2026-11-15): 0 league sides; 1 "Reserves" divisions; 3 "... B" and reserve leagues; 9 Liga
// Revelação (Portugal's under-23); 10 Premier League 2 and "U21" leagues; 18 "U20" leagues and Primavera;
// 11 and 36 "U19" leagues; 12 "U18" leagues. The rest (13-17, 21, 37) play in lower amateur divisions.

import { t } from "../i18n";

const NAMES: Record<number, string> = {
  0: "First team",
  1: "Reserves",
  3: "B team",
  13: "B team",
  14: "2nd team",
  15: "2nd team",
  16: "2nd team",
  17: "3rd team",
  9: "U23",
  10: "U21",
  18: "U20",
  11: "U19",
  36: "U19",
  12: "U18",
};

export function teamTypeName(type: number): string {
  const raw = NAMES[type] ?? "Other team";
  return t(`fm:teamTypes.${raw}`, { defaultValue: raw });
}

/** A label per team, in order: the type's name, numbered when a club has more than one of it ("U19", "U19 2"). */
export function teamLabels(types: number[]): string[] {
  const total = new Map<string, number>();
  for (const t of types) total.set(teamTypeName(t), (total.get(teamTypeName(t)) ?? 0) + 1);
  const seen = new Map<string, number>();
  return types.map((t) => {
    const name = teamTypeName(t);
    const n = (seen.get(name) ?? 0) + 1;
    seen.set(name, n);
    return (total.get(name) ?? 0) > 1 && n > 1 ? `${name} ${n}` : name;
  });
}
