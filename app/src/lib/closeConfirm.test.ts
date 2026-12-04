import { describe, expect, it } from "vitest";
import { closeDetail, confirmCloseFromSetting } from "./closeConfirm";

describe("asking before the app closes", () => {
  it("is on unless the setting says off", () => {
    expect(confirmCloseFromSetting(null)).toBe(true);
    expect(confirmCloseFromSetting(undefined)).toBe(true);
    expect(confirmCloseFromSetting("on")).toBe(true);
    expect(confirmCloseFromSetting("off")).toBe(false);
  });

  it("warns that closing stops a running scan, which writes nothing", () => {
    expect(closeDetail(true)).toBe("A scan of the game is running. Closing stops it, and the database stays as it was before the scan.");
    expect(closeDetail(false)).toBe("You can turn this question off in Settings.");
  });
});
