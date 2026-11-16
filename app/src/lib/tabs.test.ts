import { describe, expect, it } from "vitest";
import { tabForKey } from "./tabs";

const tabs = ["players", "staff"] as const;

describe("tabForKey", () => {
  it("moves with the arrow keys and wraps around", () => {
    expect(tabForKey(tabs, "players", "ArrowRight")).toBe("staff");
    expect(tabForKey(tabs, "staff", "ArrowRight")).toBe("players");
    expect(tabForKey(tabs, "players", "ArrowLeft")).toBe("staff");
  });

  it("jumps with Home and End", () => {
    expect(tabForKey(tabs, "staff", "Home")).toBe("players");
    expect(tabForKey(tabs, "players", "End")).toBe("staff");
  });

  it("ignores other keys", () => {
    expect(tabForKey(tabs, "players", "Enter")).toBeNull();
    expect(tabForKey(tabs, "players", "ArrowDown")).toBeNull();
  });
});
