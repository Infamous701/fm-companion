// Names for a team's `team_type` (db/schema.sql: 0 first team, about 3 reserves, 10 and up youth). Pure; unit-tested.

export function teamTypeName(type: number): string {
  if (type === 0) return "First team";
  if (type >= 10) return "Youth team";
  return "Reserve team";
}
