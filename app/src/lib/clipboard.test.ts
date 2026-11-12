import { describe, expect, it, vi } from "vitest";
import { copyText } from "./clipboard";

describe("copyText", () => {
  it("copies with the clipboard when it is there", async () => {
    const write = vi.fn(async () => {});
    const legacy = vi.fn(() => true);
    expect(await copyText("Kylian Mbappé", { write, legacy })).toBe(true);
    expect(write).toHaveBeenCalledWith("Kylian Mbappé");
    expect(legacy).not.toHaveBeenCalled();
  });

  it("falls back to the older route when the clipboard refuses", async () => {
    const write = vi.fn(async () => {
      throw new Error("denied");
    });
    const legacy = vi.fn(() => true);
    expect(await copyText("x", { write, legacy })).toBe(true);
    expect(legacy).toHaveBeenCalledWith("x");
  });

  it("uses the older route when there is no clipboard", async () => {
    expect(await copyText("x", { legacy: () => true })).toBe(true);
  });

  it("says no when nothing worked, and never throws", async () => {
    expect(await copyText("x", {})).toBe(false);
    const write = async () => {
      throw new Error("denied");
    };
    expect(await copyText("x", { write, legacy: () => false })).toBe(false);
  });
});
