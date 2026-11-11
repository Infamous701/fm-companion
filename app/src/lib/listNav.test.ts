import { describe, expect, it } from "vitest";
import { stepIndex } from "./listNav";

describe("stepIndex", () => {
  it("moves one option with the arrow keys", () => {
    expect(stepIndex("ArrowDown", 2, 5)).toBe(3);
    expect(stepIndex("ArrowUp", 2, 5)).toBe(1);
  });
  it("stops at either end", () => {
    expect(stepIndex("ArrowDown", 4, 5)).toBe(4);
    expect(stepIndex("ArrowUp", 0, 5)).toBe(0);
  });
  it("jumps to the ends with Home and End", () => {
    expect(stepIndex("Home", 3, 5)).toBe(0);
    expect(stepIndex("End", 1, 5)).toBe(4);
  });
  it("ignores other keys and empty lists", () => {
    expect(stepIndex("a", 1, 5)).toBeNull();
    expect(stepIndex("ArrowDown", 0, 0)).toBeNull();
  });
});
