import { describe, expect, it } from "vitest";
import { contractJobName, showContractJob } from "./jobs";

describe("contract job type", () => {
  it("is hidden on a player, whose type is always 1", () => {
    expect(showContractJob("player", 1)).toBe(false);
    expect(showContractJob("player_staff", 1)).toBe(false);
  });

  it("is shown for staff, whatever the code", () => {
    expect(showContractJob("staff", 14)).toBe(true);
    expect(showContractJob("staff", 1)).toBe(true);
  });

  it("is shown for a player-and-staff person with a staff code", () => {
    expect(showContractJob("player_staff", 17)).toBe(true);
  });

  it("is hidden when there is no value", () => {
    expect(showContractJob("staff", null)).toBe(false);
    expect(showContractJob("player", undefined)).toBe(false);
  });

  it("still names the codes matched against the game", () => {
    expect(contractJobName(14)).toBe("Scout");
    expect(contractJobName(20)).toBe("Assistant Manager");
    expect(contractJobName(1)).toBeUndefined();
  });
});
