import { describe, expect, it } from "vitest";
import { Unverified } from "./unverified";

// What the FM27 layout reports today (a sample of it).
const fm27 = new Unverified([
  "player.guide_value",
  "player.morale",
  "player.transfer_value",
  "person.personality.ambition",
  "person.personality.loyalty",
  "staff.attributes.gk_handling",
  "staff.attributes_plain.tempo",
  "clock.current_date",
]);

// An older layout that was never checked lists whole blocks.
const fm26 = new Unverified(["staff.attributes", "staff.attributes_plain", "person.job_preferences"]);

describe("unverified fields", () => {
  it("knows the individual unverified keys of a verified block", () => {
    expect(fm27.staffAttribute("gk_handling")).toBe(true);
    expect(fm27.staffAttribute("tempo")).toBe(true);
    expect(fm27.staffAttribute("coaching_attacking")).toBe(false);
    expect(fm27.personality("ambition")).toBe(true);
    expect(fm27.personality("adaptability")).toBe(false);
    expect(fm27.playerValue).toBe(true);
    expect(fm27.playerMorale).toBe(true);
    expect(fm27.jobPreferences).toBe(false);
    expect(fm27.playerAttribute("pace")).toBe(false);
  });

  it("treats a whole unverified block as every key of it", () => {
    expect(fm26.staffAttribute("coaching_attacking")).toBe(true);
    expect(fm26.staffAttribute("anything")).toBe(true);
    expect(fm26.jobPreferences).toBe(true);
    expect(fm26.playerValue).toBe(false);
  });

  it("starts empty", () => {
    const none = new Unverified([]);
    expect(none.size).toBe(0);
    expect(none.staffAttribute("x") || none.playerValue || none.personality("x")).toBe(false);
  });
});
