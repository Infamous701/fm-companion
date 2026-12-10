import { describe, expect, it } from "vitest";
import { emptyListText, NOTHING_READ_TEXT } from "./emptyList";

describe("emptyListText", () => {
  it("says how to fill an empty database instead of blaming the filters", () => {
    expect(emptyListText("players", false)).toBe(NOTHING_READ_TEXT);
  });

  it("blames the filters once there is data, or while that is not known", () => {
    expect(emptyListText("players", true)).toBe("No players match these filters.");
    expect(emptyListText("clubs", null)).toBe("No clubs match these filters.");
  });
});
