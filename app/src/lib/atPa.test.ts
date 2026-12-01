import { describe, expect, it } from "vitest";
import type { ProjectedValue } from "../bindings";
import { CA_TITLE, MIN_HEADROOM, atPaState, gainText, paTitle, projectedTitle, projectionMap } from "./atPa";

const pv = (name: string, value: number, extra: Partial<ProjectedValue> = {}): ProjectedValue => ({
  name,
  value,
  fixed: false,
  uncertain: false,
  ...extra,
});

/** An AtPa with the fields these tests do not care about filled in. */
const atPa = (attributes: ProjectedValue[], target = 150) => ({ target, position: "ST", based_on: null, attributes, roles: null });

describe("atPaState", () => {
  it("offers the projection when there is room to grow", () => {
    expect(atPaState({ ca: 100, pa: 150, at_pa: atPa([pv("pace", 15)], 150) })).toBe("available");
  });
  it("calls a player near his PA at his ceiling, with or without a projection", () => {
    expect(atPaState({ ca: 150, pa: 150 + MIN_HEADROOM - 1, at_pa: atPa([pv("pace", 15)], 152) })).toBe("ceiling");
    expect(atPaState({ ca: 150, pa: 150, at_pa: null })).toBe("ceiling");
  });
  it("offers nothing when the model has no projection", () => {
    expect(atPaState({ ca: 100, pa: 150, at_pa: null })).toBe("none");
    expect(atPaState({ ca: 100, pa: 150, at_pa: atPa([], 150) })).toBe("none");
  });
});

describe("gainText", () => {
  it("shows gains and losses, nothing when unchanged", () => {
    expect(gainText(11, 16)).toBe("+5");
    expect(gainText(16, 14)).toBe("−2");
    expect(gainText(12, 12)).toBe("");
  });
});

describe("projectionMap and projectedTitle", () => {
  it("maps by name", () => {
    const m = projectionMap({ at_pa: atPa([pv("pace", 17), pv("finishing", 15)], 170) });
    expect(m.get("finishing")?.value).toBe(15);
    expect(projectionMap({ at_pa: null }).size).toBe(0);
  });
  it("explains fixed, uncertain and ordinary values in both PA and forecast modes", () => {
    expect(projectedTitle(20, pv("left_foot", 20, { fixed: true }))).toContain("does not change");
    expect(projectedTitle(12, pv("determination", 15, { uncertain: true }))).toContain("Uncertain");
    expect(projectedTitle(11, pv("pace", 16))).toContain("about 16 if they reach their PA");
    expect(projectedTitle(11, pv("pace", 14), "forecast")).toContain("about 14 in 3 years");
  });
});

describe("the switch's tooltips", () => {
  const at_pa = { ...atPa([pv("pace", 17)], 200), position: "AMC", based_on: { name: "Free Role", position: "AMC", score: 17.7 } };
  it("names the ability, like the CA one, and what the PA view is based on", () => {
    expect(CA_TITLE).toBe("Current ability");
    expect(paTitle({ at_pa })).toBe("Potential ability: projected as AMC (Free Role).");
    expect(paTitle({ at_pa: null })).toBe("Potential ability.");
  });
  it("has no ceiling wording or the long text", () => {
    for (const t of [paTitle({ at_pa }), paTitle({ at_pa: null }), CA_TITLE]) {
      expect(t).not.toMatch(/ceiling|forecast|Most players|1.5|dashed|feet|If he reaches|from his best role/i);
    }
  });
});
