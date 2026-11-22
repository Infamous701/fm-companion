import { describe, expect, it } from "vitest";
import type { FieldDef, Filter } from "../bindings";
import { preferredRoleLine, ROLE_LINES, rolesForLine, rolesForPositions } from "./roleGroups";

const role = (name: string): FieldDef => ({ key: `role.${name}`, label: name, group: "Roles", kind: "number" });

const SAMPLE: FieldDef[] = [
  role("Goalkeeper"),
  role("Ball-Playing Centre-Back"),
  role("Deep-Lying Playmaker"),
  role("Advanced Playmaker"),
  role("Poacher"),
];

describe("rolesForLine", () => {
  it("lists only the roles offered on that pitch line", () => {
    expect(ROLE_LINES.map((l) => l.id)).toEqual(["gk", "def", "mid", "att"]);
    expect(rolesForLine(SAMPLE, "gk").map((d) => d.label)).toEqual(["Goalkeeper"]);
    expect(rolesForLine(SAMPLE, "def").map((d) => d.label)).toEqual(["Ball-Playing Centre-Back"]);
    expect(rolesForLine(SAMPLE, "mid").map((d) => d.label)).toEqual(["Deep-Lying Playmaker", "Advanced Playmaker"]);
    expect(rolesForLine(SAMPLE, "att").map((d) => d.label)).toEqual(["Advanced Playmaker", "Poacher"]);
  });
});

describe("rolesForPositions", () => {
  it("returns the union of roles offered at the selected positions", () => {
    expect(rolesForPositions(SAMPLE, new Set())).toEqual([]);
    expect(rolesForPositions(SAMPLE, new Set(["GK"])).map((d) => d.label)).toEqual(["Goalkeeper"]);
    expect(rolesForPositions(SAMPLE, new Set(["AMC", "ST"])).map((d) => d.label)).toEqual(["Advanced Playmaker", "Poacher"]);
  });
});

describe("preferredRoleLine", () => {
  const f = (field: string, value: Filter["value"]): Filter => ({ field, op: "eq", value });

  it("maps an active position filter to its pitch line", () => {
    expect(preferredRoleLine([f("best_position", "GK")])).toBe("gk");
    expect(preferredRoleLine([f("best_position", ["DC", "DR"])])).toBe("def");
    expect(preferredRoleLine([f("pos.MC", 15)])).toBe("mid");
    expect(preferredRoleLine([f("pos.ST", 15)])).toBe("att");
    expect(preferredRoleLine([f("ca", 150)])).toBeNull();
  });
});
