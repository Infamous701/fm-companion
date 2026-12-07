import { describe, expect, it } from "vitest";
import { describeInjury, durationWords, filterStages, fitsUnit, injuryDetail, injuryLine, injuryText, injuryTitle, injuryWord, inUnit, outFor, outBounds, outText, parseDuration, stagesFilter, switchUnit, treatmentLabel, unitFor, viewFacts, withUnit, type InjuryFacts } from "./injury";

const fit: InjuryFacts = { injury: null, injury_name: null, injury_return: null, injury_fit: null };
const achilles: InjuryFacts = { injury: "injured", injury_name: "ruptured Achilles tendon", injury_return: "2026-11-10", injury_fit: "2026-12-10" };
const ankle: InjuryFacts = { injury: "returning", injury_name: "twisted ankle", injury_return: "2026-07-10", injury_fit: "2026-07-31" };

describe("injury tags", () => {
  it("say Injured or Returning, nothing when fit", () => {
    expect(injuryText(achilles)).toBe("Injured");
    expect(injuryText(ankle)).toBe("Returning");
    expect(injuryText(fit)).toBeNull();
  });
  it("put the injury and how long he is out in the tooltip, no dates", () => {
    expect(injuryTitle({ ...achilles, injury_days: 115 })).toBe("Ruptured Achilles tendon: out for 4 months");
    expect(injuryTitle(achilles)).toBe("Ruptured Achilles tendon");
    expect(injuryTitle(ankle)).toBe("Back in training after a twisted ankle");
    expect(injuryTitle({ ...ankle, injury_name: "ruptured ankle ligaments" })).toBe("Back in training after ruptured ankle ligaments");
    expect(injuryTitle({ ...ankle, injury_name: "bruised pelvis" })).toBe("Back in training after a bruised pelvis");
    expect(injuryTitle(fit)).toBeUndefined();
  });

});

describe("how long until he is back", () => {
  it("counts days, then weeks, then months", () => {
    expect(outFor(1)).toBe("1 day");
    expect(outFor(13)).toBe("13 days");
    expect(outFor(14)).toBe("2 weeks");
    expect(outFor(52)).toBe("7 weeks");
    expect(outFor(56)).toBe("2 months");
    expect(outFor(115)).toBe("4 months");
    expect(outFor(null)).toBeNull();
    expect(outFor(0)).toBeNull();
    expect(outFor(2_900_000)).toBeNull();
  });
});

describe("injury filters", () => {
  it("turn the panel's toggles into one filter, none for none or all", () => {
    expect(stagesFilter(new Set(["injured"]))).toEqual({ field: "injury", op: "in", value: ["injured"] });
    expect(stagesFilter(new Set(["fit", "returning"]))).toEqual({ field: "injury", op: "in", value: ["returning", "fit"] });
    expect(stagesFilter(new Set())).toBeNull();
    expect(stagesFilter(new Set(["injured", "returning", "fit"]))).toBeNull();
    expect([...filterStages({ field: "injury", op: "in", value: ["returning", "fit"] })]).toEqual(["returning", "fit"]);
    expect(filterStages({ field: "ca", op: "gte", value: 150 }).size).toBe(0);
  });
  it("read the search box's words", () => {
    expect(injuryWord("injured", false)).toEqual(["injured"]);
    expect(injuryWord("injured", true)).toEqual(["returning", "fit"]);
    expect(injuryWord("returning", false)).toEqual(["returning"]);
    expect(injuryWord("fit", false)).toBeNull();
  });
  it("read as words on a chip", () => {
    const f = (value: string[]) => describeInjury({ field: "injury", op: "in", value });
    expect(f(["injured"])).toBe("Injured");
    expect(f(["returning", "fit"])).toBe("Not injured");
    expect(f(["returning"])).toBe("Returning from injury");
    expect(describeInjury({ field: "ca", op: "gte", value: 1 })).toBeNull();
  });
});

describe("the profile's injury line", () => {
  const view = { name: "ruptured Achilles tendon", start_date: "2026-04-14", return_date: "2026-11-10", fit_date: "2026-12-10", stage: "injured", treatment: 2, days_left: 115 };
  it("gives the dates, and no return date once he is back in training", () => {
    expect(injuryLine(view)).toBe("Ruptured Achilles tendon · out for 4 months");
    expect(injuryDetail(view)).toBe("Injured 14 Apr 2026 · back 10 Nov 2026 · fully fit 10 Dec 2026 · Specialist");
    expect(injuryLine({ ...view, stage: "returning", days_left: null })).toBe("Ruptured Achilles tendon");
    expect(injuryDetail({ ...view, stage: "returning", days_left: null })).toBe("Injured 14 Apr 2026 · fully fit 10 Dec 2026 · Specialist");
    expect(viewFacts(view)).toEqual({ injury: "injured", injury_name: "ruptured Achilles tendon", injury_return: "2026-11-10", injury_fit: "2026-12-10", injury_days: 115 });
  });
  it("names the treatments the game names", () => {
    expect([
      treatmentLabel(1),
      treatmentLabel(2),
      treatmentLabel(8),
      treatmentLabel(16),
      treatmentLabel(32),
      treatmentLabel(99),
    ]).toEqual(["Physio", "Specialist", "Send Home", "Protective Gear", "Club Doctor", null]);
  });
});

describe("how long he is out", () => {
  it("takes weeks or months only, a month being 30 days", () => {
    expect(parseDuration("2w")).toBe(14);
    expect(parseDuration("3 months")).toBe(90);
    expect(parseDuration("1.5m")).toBe(45);
    expect(parseDuration("10")).toBeNull();
    expect(parseDuration("10d")).toBeNull();
    expect(parseDuration("")).toBeNull();
  });
  it("reads a chip's time back in weeks or months", () => {
    expect(durationWords(14)).toBe("2 weeks");
    expect(durationWords(30)).toBe("1 month");
    expect(durationWords(90)).toBe("3 months");
    expect(durationWords(45)).toBe("1.5 months");
  });
  it("shows and takes the boxes' numbers in the switch's unit", () => {
    expect(unitFor([])).toBe("m");
    expect(unitFor([14, 21])).toBe("w");
    expect(unitFor([14, 90])).toBe("m");
    expect(inUnit(90, "m")).toBe("3");
    expect(inUnit(30, "w")).toBe("4.3");
    expect(withUnit("3", "w")).toBe("3w");
    expect(fitsUnit(60, "m")).toBe(true);
    expect(fitsUnit(60, "w")).toBe(false);
    expect(fitsUnit(105, "m")).toBe(true);
    expect(withUnit("2m", "w")).toBe("2m");
  });
  it("words the column in weeks, then months", () => {
    expect(outText(3)).toBe("1 wk");
    expect(outText(21)).toBe("3 wks");
    expect(outText(115)).toBe("4 mo");
    expect(outText(2_900_000)).toBe("Unknown");
  });
  it("keeps the boxes' numbers when the unit switch moves", () => {
    const age = { field: "age", op: "lte" as const, value: 21 };
    const tenMonths = [{ field: "injury_out", op: "gte" as const, value: 300 }, age];
    expect(switchUnit(tenMonths, "m", "w")).toEqual([{ field: "injury_out", op: "gte", value: 70 }, age]);
    expect(switchUnit([{ field: "injury_out", op: "lte", value: 21 }], "w", "m")).toEqual([{ field: "injury_out", op: "lte", value: 90 }]);
    expect(switchUnit(tenMonths, "m", "m")).toBe(tenMonths);
  });
  it("reads the bounds a filter list sets", () => {
    expect(outBounds([{ field: "injury_out", op: "gte", value: 30 }, { field: "age", op: "lte", value: 21 }])).toEqual({ min: 30, max: null });
  });
});
