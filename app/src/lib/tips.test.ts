import { describe, expect, it } from "vitest";
import { markSeen, tipOrder, TIPS, type Tip } from "./tips";

const tip = (id: string, added: string): Tip => ({ id, added, text: `${id}.` });

describe("start screen tips", () => {
  it("has distinct ids and texts, each a single sentence with a date", () => {
    expect(TIPS.length).toBeGreaterThan(5);
    expect(new Set(TIPS.map((t) => t.id)).size).toBe(TIPS.length);
    expect(new Set(TIPS.map((t) => t.text)).size).toBe(TIPS.length);
    for (const t of TIPS) {
      expect(t.text.endsWith("."), t.id).toBe(true);
      expect(t.added, t.id).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    }
  });

  it("shows tips not seen yet first, newest first, and later in the list counts as newer on the same date", () => {
    const tips = [tip("a", "2026-11-01"), tip("b", "2026-11-20"), tip("c", "2026-11-01"), tip("d", "2026-11-10")];
    const order = tipOrder(tips, new Set(["b"]), () => 0);
    expect(order.map((t) => t.id)).toEqual(["d", "c", "a", "b"]);
  });

  it("brings every tip exactly once, and shuffles them once all have been seen", () => {
    const tips = TIPS;
    const all = new Set(tips.map((t) => t.id));
    const seq = [0.9, 0.1, 0.5, 0.3, 0.7];
    let k = 0;
    const order = tipOrder(tips, all, () => seq[k++ % seq.length]);
    expect(order).toHaveLength(tips.length);
    expect(new Set(order.map((t) => t.id))).toEqual(all);
    expect(order.map((t) => t.id)).not.toEqual(tips.map((t) => t.id));
    // a random number of exactly 1 (out of range) does not lose a tip
    expect(new Set(tipOrder(tips, all, () => 1).map((t) => t.id))).toEqual(all);
  });

  it("remembers the tip just shown, once, and forgets tips that no longer exist", () => {
    const tips = [tip("a", "2026-11-01"), tip("b", "2026-11-02")];
    expect(markSeen([], "a", tips)).toEqual(["a"]);
    expect(markSeen(["a"], "a", tips)).toEqual(["a"]);
    expect(markSeen(["gone", "a"], "b", tips)).toEqual(["a", "b"]);
  });
});
