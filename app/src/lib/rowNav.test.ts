import { describe, expect, it } from "vitest";
import { stepRow } from "./rowNav";

describe("stepRow", () => {
  it("moves one row down or up", () => {
    expect(stepRow(0, 3, "ArrowDown")).toBe(1);
    expect(stepRow(2, 3, "ArrowUp")).toBe(1);
  });
  it("stops at either end and ignores other keys", () => {
    expect(stepRow(2, 3, "ArrowDown")).toBeNull();
    expect(stepRow(0, 3, "ArrowUp")).toBeNull();
    expect(stepRow(1, 3, "Enter")).toBeNull();
  });
});
