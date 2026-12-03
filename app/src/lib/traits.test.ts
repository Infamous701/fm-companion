import { describe, expect, it } from "vitest";
import { capsText, hasYouthCaps, intlText, traitLabel } from "./traits";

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
