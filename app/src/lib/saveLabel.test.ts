import { describe, expect, it } from "vitest";
import { saveLabel, saveStorage } from "./saveLabel";

describe("saveLabel", () => {
  it("uses the save name", () => {
    expect(saveLabel({ manager_name: "Test G", save_name: "Test G - Liverpool" })).toBe("Test G - Liverpool");
  });

  it("falls back to the manager name when there is no save name", () => {
    expect(saveLabel({ manager_name: "Test G", save_name: null })).toBe("Test G");
  });

  it("falls back when the save name is blank", () => {
    expect(saveLabel({ manager_name: "Test G", save_name: "   " })).toBe("Test G");
  });
});

describe("saveStorage", () => {
  it("says Cloud or Local when the scan read the flag", () => {
    expect(saveStorage({ cloud: true })).toBe("Cloud");
    expect(saveStorage({ cloud: false })).toBe("Local");
  });

  it("says nothing when the flag is unknown", () => {
    expect(saveStorage({ cloud: null })).toBeNull();
  });
});
