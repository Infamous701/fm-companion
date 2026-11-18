import { describe, expect, it } from "vitest";
import { describeWords, levelWord, pickedWords, reputationLevelWord, statusWord, WORD_FIELDS, wordsFilter } from "./clubLevels";
import type { Filter } from "../bindings";

describe("levelWord", () => {
  it("names facilities as the game did for the clubs checked", () => {
    // stored -> word, as read off the game's Facilities page
    const seen: [number, string][] = [
      [1, "Poor"], [3, "Poor"], [4, "Basic"], [5, "Basic"], [6, "Below Average"], [7, "Below Average"], [8, "Adequate"],
      [9, "Adequate"], [10, "Average"], [11, "Average"], [12, "Good"], [13, "Good"], [14, "Great"], [15, "Great"],
      [16, "Excellent"], [17, "Excellent"], [18, "Superb"], [19, "Superb"], [20, "State of the Art"],
    ];
    for (const [v, w] of seen) expect(levelWord("facilities", v)).toBe(w);
  });

  it("names academy coaching", () => {
    const seen: [number, string][] = [
      [1, "Basic"], [2, "Basic"], [3, "Fairly Basic"], [5, "Fairly Basic"], [6, "Average"], [9, "Average"], [10, "Adequate"],
      [13, "Adequate"], [14, "Good"], [16, "Good"], [17, "Excellent"], [19, "Excellent"],
    ];
    for (const [v, w] of seen) expect(levelWord("coaching", v)).toBe(w);
    expect(levelWord("coaching", 20)).toBe("Exceptional"); // F.C. Barcelona
  });

  it("names youth recruitment", () => {
    const seen: [number, string][] = [
      [1, "Limited"], [2, "Limited"], [3, "Basic"], [5, "Basic"], [6, "Fairly Basic"], [8, "Fairly Basic"], [9, "Average"],
      [11, "Average"], [12, "Above Average"], [14, "Above Average"], [15, "Good"], [16, "Good"], [17, "Excellent"], [19, "Excellent"],
      [20, "Exceptional"],
    ];
    for (const [v, w] of seen) expect(levelWord("recruitment", v)).toBe(w);
  });

  it("calls 0 None and leaves a missing value empty", () => {
    expect(levelWord("recruitment", 0)).toBe("None");
    expect(levelWord("facilities", null)).toBe("");
    expect(levelWord("facilities", 21)).toBe("21");
  });
});

describe("reputationLevelWord", () => {
  it("names the six levels, low to high, and nothing else", () => {
    expect([0, 1, 2, 3, 4, 5].map(reputationLevelWord)).toEqual(["Obscure", "Local", "Regional", "National", "Continental", "Worldwide"]);
    expect(reputationLevelWord(6)).toBe("");
    expect(reputationLevelWord(null)).toBe("");
  });
});

describe("statusWord", () => {
  it("names the three statuses and nothing else", () => {
    expect([1, 2, 3].map(statusWord)).toEqual(["Professional", "Semi-Professional", "Amateur"]);
    expect(statusWord(0)).toBe("");
    expect(statusWord(null)).toBe("");
  });
});

describe("filtering by the game's words", () => {
  const words = (field: string) => WORD_FIELDS[field].map((o) => o.word);

  it("cover every stored value once, in order, with the word the column shows", () => {
    const kinds = { training_facilities: "facilities", youth_facilities: "facilities", academy_coaching: "coaching", youth_recruitment: "recruitment" } as const;
    for (const [field, kind] of Object.entries(kinds)) {
      const values = WORD_FIELDS[field].flatMap((o) => o.values);
      expect(values).toEqual(field === "training_facilities" ? Array.from({ length: 20 }, (_, i) => i + 1) : Array.from({ length: 21 }, (_, i) => i));
      for (const o of WORD_FIELDS[field]) for (const v of o.values) expect(levelWord(kind, v)).toBe(o.word);
    }
    expect(words("reputation_level")).toEqual(["Obscure", "Local", "Regional", "National", "Continental", "Worldwide"]);
    for (const o of WORD_FIELDS.reputation_level) expect(reputationLevelWord(o.values[0])).toBe(o.word);
    expect(words("professional_status")).toEqual(["Professional", "Semi-Professional", "Amateur"]);
    for (const o of WORD_FIELDS.professional_status) expect(statusWord(o.values[0])).toBe(o.word);
  });

  it("have None only where the game stores it", () => {
    expect(words("training_facilities")[0]).toBe("Poor");
    expect(words("youth_facilities")[0]).toBe("None");
    expect(words("academy_coaching")[0]).toBe("None");
  });

  it("turn picked words into exactly their values, and back", () => {
    const f = wordsFilter("training_facilities", new Set(["Great", "State of the Art"]));
    expect(f).toEqual({ field: "training_facilities", op: "in", value: [14, 15, 20] });
    expect(pickedWords("training_facilities", [f!])).toEqual(new Set(["Great", "State of the Art"]));
    expect(wordsFilter("reputation_level", new Set(["Worldwide"]))).toEqual({ field: "reputation_level", op: "eq", value: 5 });
    expect(wordsFilter("reputation_level", new Set())).toBeNull();
    expect(pickedWords("reputation_level", [])).toEqual(new Set());
  });

  it("read typed numbers as the words they fully cover", () => {
    const min15: Filter = { field: "training_facilities", op: "gte", value: 15 };
    expect(pickedWords("training_facilities", [min15])).toEqual(new Set(["Excellent", "Superb", "State of the Art"]));
    const min14: Filter = { field: "training_facilities", op: "gte", value: 14 };
    expect(pickedWords("training_facilities", [min14])).toEqual(new Set(["Great", "Excellent", "Superb", "State of the Art"]));
  });

  it("describe a filter in words, and say when typed numbers cut a word in two", () => {
    expect(describeWords("training_facilities", [{ field: "training_facilities", op: "in", value: [14, 15, 20] }])).toBe("Great, State of the Art");
    expect(describeWords("training_facilities", [{ field: "training_facilities", op: "gte", value: 15 }])).toBe("part of Great, Excellent, Superb, State of the Art");
    expect(describeWords("reputation_level", [{ field: "reputation_level", op: "gte", value: 3 }])).toBe("National, Continental, Worldwide");
    expect(describeWords("training_facilities", [{ field: "training_facilities", op: "gte", value: 30 }])).toBe("none");
    expect(describeWords("name", [{ field: "name", op: "contains", value: "x" }])).toBeNull();
  });
});
