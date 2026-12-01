import { describe, expect, it } from "vitest";
import { saveJson, subscribeJson } from "./persist";

describe("persist cross-mount sync", () => {
  it("notifies active subscribers when saveJson writes a valid value and stops after unsubscribe", () => {
    const seen: (number | null)[] = [];
    const isNumOrNull = (v: unknown): v is number | null => v === null || typeof v === "number";
    const unsub = subscribeJson("test.panel.width", isNumOrNull, (v) => seen.push(v));

    saveJson("test.panel.width", 420);
    saveJson("test.panel.width", "not-a-number"); // rejected by validator
    saveJson("test.panel.width", null);
    saveJson("other.key", 999);

    unsub();
    saveJson("test.panel.width", 500);

    expect(seen).toEqual([420, null]);
  });
});
