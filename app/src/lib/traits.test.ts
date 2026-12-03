import { describe, expect, it } from "vitest";
import { capsText, describeTraits, findTraits, hasYouthCaps, intlText, NO_TRAITS, searchTraits, TRAIT_KEYS, traitLabel, traitPick, traitsFilter, withoutTrait, withTrait, withTraitColumns, autoTraitColumns, traitChips, traitOfColumn, traitGroupOf, inTraitOrder } from "./traits";

describe("intlText", () => {
  const r = (intl_caps: number | null, intl_goals: number | null, youth_caps: number | null, youth_goals: number | null) => ({
    intl_caps,
    intl_goals,
    youth_caps,
    youth_goals,
  });

  it("puts senior and youth records on one line", () => {
    expect(intlText(r(207, 125, 18, 14))).toBe("207 caps, 125 goals · Yth 18 caps, 14 goals");
  });

  it("leaves out a half without caps", () => {
    expect(intlText(r(33, 7, 0, 0))).toBe("33 caps, 7 goals");
    expect(intlText(r(0, 0, 4, 1))).toBe("Yth 4 caps, 1 goal");
    expect(hasYouthCaps(r(0, 0, 4, 1))).toBe(true);
    expect(hasYouthCaps(r(33, 7, 0, 0))).toBe(false);
  });

  it("is null without any caps, or before a scan read them", () => {
    expect(intlText(r(0, 0, 0, 0))).toBeNull();
    expect(intlText(r(null, null, null, null))).toBeNull();
  });
});

describe("traitLabel", () => {
  it("capitalises every word of a layout key", () => {
    expect(traitLabel("cuts_inside_from_right_wing")).toBe("Cuts Inside From Right Wing");
    expect(traitLabel("runs_with_ball_down_left")).toBe("Runs With Ball Down Left");
    expect(traitLabel("gets_into_opposition_area")).toBe("Gets Into Opposition Area");
  });

  it("uses the game's wording where a key cannot say it", () => {
    expect(traitLabel("plays_one_twos")).toBe("Plays One-Twos");
    expect(traitLabel("arrives_late_in_opponents_area")).toBe("Arrives Late In Opponents' Area");
    expect(traitLabel("likes_to_try_to_beat_offside_trap")).toBe("Tries To Beat Offside Trap");
  });
});

describe("capsText", () => {
  it("says caps and goals, singular for one", () => {
    expect(capsText(121, 85)).toBe("121 caps, 85 goals");
    expect(capsText(1, 1)).toBe("1 cap, 1 goal");
    expect(capsText(33, 0)).toBe("33 caps, 0 goals");
  });

  it("is null without caps", () => {
    expect(capsText(0, 0)).toBeNull();
    expect(capsText(null, null)).toBeNull();
    expect(capsText(undefined, undefined)).toBeNull();
  });

  it("leaves goals out when they were not read", () => {
    expect(capsText(5, null)).toBe("5 caps");
  });
});

describe("the traits filter", () => {
  it("groups every trait the layout names, each once", async () => {
    const { readFileSync } = await import("node:fs");
    const layout = JSON.parse(readFileSync(new URL("../../../layouts/fm27-27.0.json", import.meta.url), "utf8"));
    const named = Object.keys(layout.person.traits.bits).filter((k) => !k.startsWith("_"));
    expect([...TRAIT_KEYS].sort()).toEqual([...named].sort());
    expect(new Set(TRAIT_KEYS).size).toBe(TRAIT_KEYS.length);
  });

  it("takes a filter apart and puts it back", () => {
    const f = { field: "traits", op: "in" as const, value: ["curls_ball", "!stops_play", "curls_ball"] };
    expect(traitPick(f)).toEqual({ want: ["curls_ball"], not: ["stops_play"], all: false });
    expect(traitsFilter(traitPick(f))).toEqual({ field: "traits", op: "in", value: ["curls_ball", "!stops_play"] });
    expect(traitPick(undefined)).toEqual(NO_TRAITS);
    expect(traitsFilter(NO_TRAITS)).toBeNull();
  });

  it("moves a trait between wanted and ruled out, and drops it", () => {
    let p = withTrait(NO_TRAITS, "curls_ball", false);
    p = withTrait(p, "stops_play", true);
    expect(p).toEqual({ want: ["curls_ball"], not: ["stops_play"], all: true });
    expect(withTrait(p, "curls_ball", true)).toEqual({ want: [], not: ["stops_play", "curls_ball"], all: true });
    expect(withoutTrait(p, "stops_play")).toEqual({ want: ["curls_ball"], not: [], all: true });
  });

  it("names a filter on its chip", () => {
    const chip = (op: "in" | "contains", ...value: string[]) => describeTraits({ field: "traits", op, value });
    expect(chip("contains", "curls_ball")).toBe("Traits: Curls Ball");
    expect(chip("contains", "curls_ball", "shoots_with_power", "!dives_into_tackles")).toBe(
      "Traits: Curls Ball, Shoots With Power (all) · not Dives Into Tackles",
    );
    expect(chip("in", "curls_ball", "places_shots")).toBe("Traits: Curls Ball, Places Shots (any)");
    expect(chip("in", "!stops_play")).toBe("Traits: not Stops Play");
  });

  it("finds traits by name for the search box and the picker", () => {
    expect(findTraits("curls")).toEqual(["curls_ball"]);
    expect(findTraits("dives_into_tackles")).toEqual(["dives_into_tackles"]);
    expect(findTraits("cuts")).toHaveLength(3);
    expect(findTraits("")).toEqual([]);
    expect(searchTraits("cut left")).toEqual(["cuts_inside_from_left_wing"]);
    expect(searchTraits("  ")).toEqual(TRAIT_KEYS);
  });
});

describe("trait columns and chips", () => {
  const traits = (op: "in" | "contains", ...value: string[]) => ({ field: "traits", op, value });

  it("adds a yes/no column per trait to a player catalogue only", () => {
    const player = withTraitColumns([{ key: "traits", label: "Traits", kind: "text", group: "Traits" }]);
    expect(player).toHaveLength(1 + TRAIT_KEYS.length);
    expect(player).toContainEqual({ key: "trait.curls_ball", label: "Curls Ball", kind: "bool", group: "Traits" });
    expect(withTraitColumns([{ key: "ca", label: "CA", kind: "number", group: "Ability" }])).toHaveLength(1);
    expect(traitOfColumn("trait.curls_ball")).toBe("curls_ball");
    expect(traitOfColumn("traits")).toBeNull();
  });

  it("shows a column per wanted trait only when any of several will do, and not twice", () => {
    expect(autoTraitColumns([traits("in", "curls_ball", "places_shots", "!stops_play")], [])).toEqual(["trait.curls_ball", "trait.places_shots"]);
    expect(autoTraitColumns([traits("in", "curls_ball", "places_shots")], ["trait.places_shots"])).toEqual(["trait.curls_ball"]);
    expect(autoTraitColumns([traits("contains", "curls_ball", "places_shots")], [])).toEqual([]);
    expect(autoTraitColumns([traits("in", "curls_ball")], [])).toEqual([]);
    expect(autoTraitColumns([], [])).toEqual([]);
  });

  it("makes a chip per trait, each removing only its own trait", () => {
    const chips = traitChips(traits("in", "curls_ball", "places_shots", "!stops_play"));
    expect(chips.map((c) => c.text)).toEqual(["Curls Ball · any", "Places Shots · any", "Not Stops Play"]);
    expect(chips.map((c) => c.out)).toEqual([false, false, true]);
    expect(chips[0].field).toBe("trait.curls_ball");
    expect(chips[0].without).toEqual(traits("in", "places_shots", "!stops_play"));
    expect(traitChips(traits("contains", "curls_ball", "places_shots")).map((c) => c.text)).toEqual(["Curls Ball", "Places Shots"]);
    expect(traitChips(traits("contains", "curls_ball"))[0].without).toBeNull();
  });
});

describe("traits in a profile", () => {
  it("names a trait's group and orders traits by the picker", () => {
    expect(traitGroupOf("curls_ball")).toBe("Shooting");
    expect(traitGroupOf("nonsense")).toBeNull();
    expect(inTraitOrder(["will_play_football_as_long_as_possible", "shoots_with_power", "arrives_late_in_opponents_area", "x"])).toEqual([
      "arrives_late_in_opponents_area",
      "shoots_with_power",
      "will_play_football_as_long_as_possible",
      "x",
    ]);
  });
});
