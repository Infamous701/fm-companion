import { describe, expect, it } from "vitest";
import { preferredFoot } from "./foot";

describe("preferredFoot", () => {
  it("picks the stronger foot", () => {
    expect(preferredFoot(5, 20)).toBe("Right footed");
    expect(preferredFoot(18, 8)).toBe("Left footed");
  });
  it("calls two strong feet either foot", () => {
    expect(preferredFoot(15, 20)).toBe("Either foot");
    expect(preferredFoot(10, 10)).toBe("Either foot");
  });
  it("is null when unknown", () => {
    expect(preferredFoot(null, 20)).toBeNull();
    expect(preferredFoot(undefined, undefined)).toBeNull();
  });
});
