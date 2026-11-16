import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { allKeys, attributeLabel, PLAYER_GROUPS, STAFF_GROUPS } from "./groups";

// The real layout file: the source of the attribute names the database holds.
const layout = JSON.parse(
  readFileSync(fileURLToPath(new URL("../../../layouts/fm26-26.3.json", import.meta.url)), "utf8"),
) as { player: { attributes: { keys: Record<string, string> } }; staff: Record<string, { keys?: Record<string, string> }> };

const sorted = (a: string[]) => [...a].sort();
const duplicates = (a: string[]) => a.filter((k, i) => a.indexOf(k) !== i);

describe("attribute groups", () => {
  it("place every player attribute of the layout exactly once", () => {
    const keys = allKeys(PLAYER_GROUPS);
    expect(duplicates(keys)).toEqual([]);
    expect(sorted(keys)).toEqual(sorted(Object.keys(layout.player.attributes.keys)));
    expect(keys).toHaveLength(54);
  });

  it("place every staff attribute of the layout exactly once", () => {
    const keys = allKeys(STAFF_GROUPS);
    const fromLayout = [
      ...Object.keys(layout.staff.attributes?.keys ?? {}),
      ...Object.keys(layout.staff.attributes_plain?.keys ?? {}),
    ];
    expect(duplicates(keys)).toEqual([]);
    expect(sorted(keys)).toEqual(sorted(fromLayout));
    expect(keys).toHaveLength(49);
  });

  it("mark only the groups FM does not show as hidden", () => {
    expect(PLAYER_GROUPS.filter((g) => g.hiddenInGame).map((g) => g.title)).toEqual(["Hidden"]);
    expect(STAFF_GROUPS.filter((g) => g.hiddenInGame).map((g) => g.title)).toEqual(["Hidden"]);
    // in the order of the staff profile and filter panel (Personality, not a group here, goes after Knowledge)
    expect(STAFF_GROUPS.map((g) => g.title)).toEqual(["Coaching", "Mental", "Knowledge", "Medical", "Scouting", "Hidden"]);
    // 21 staff attributes are on FM's profile; the rest are hidden
    expect(STAFF_GROUPS.filter((g) => !g.hiddenInGame).flatMap((g) => g.keys)).toHaveLength(21);
  });

  it("label attributes the way FM does", () => {
    expect(attributeLabel("free_kicks")).toBe("Free Kick Taking");
    expect(attributeLabel("gk_shot_stopping")).toBe("Goalkeeping");
    expect(attributeLabel("coaching_set_pieces")).toBe("Set Pieces");
    expect(attributeLabel("natural_fitness")).toBe("Natural Fitness");
    expect(attributeLabel("pace")).toBe("Pace");
    expect(attributeLabel("gk_handling")).toBe("GK Handling");
    expect(attributeLabel("gk_distribution")).toBe("GK Distribution");
  });
});
