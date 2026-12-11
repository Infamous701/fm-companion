import { describe, expect, it } from "vitest";
import type { PlayerProfile, StaffProfile } from "../bindings";
import { baselineDiff, bestIndexes, isSortable, MAX_COMPARE, MIN_COMPARE, moveToFirst, nextSort, orderBy, playerSections, staffSections, traitsSection, worstIndexes, type Formatters } from "./compare";

const fmt: Formatters = { money: (p) => `£${p}`, wage: (w) => `£${w}/wk` };

/** A player with only the fields a comparison reads. */
function player(over: {
  uid: number;
  name: string;
  ca: number;
  pa: number;
  age?: number | null;
  pos?: string;
  attrs?: Record<string, number>;
  positions?: Record<string, number>;
  value?: number | null;
  wage?: number | null;
  notForSale?: boolean;
  /** For a player not for sale: the app's figure, the last value the game gave (`asOf`) or an estimate. */
  estimate?: { asOf: string | null };
  role?: { name: string; position: string; score: number };
}): PlayerProfile {
  const kv = (o: Record<string, number> = {}) => Object.entries(o).map(([name, value]) => ({ name, value }));
  return {
    person: {
      uid: over.uid,
      name: over.name,
      age: over.age === undefined ? 25 : over.age,
      kind: "player",
      contract: { wage: over.wage ?? null, expires: "2030-06-30", not_for_sale: over.notForSale ?? false },
    },
    ca: over.ca,
    pa: over.pa,
    home_reputation: 5000,
    current_reputation: 6000,
    world_reputation: 7000,
    height_cm: 180,
    left_foot: 8,
    right_foot: 18,
    value: over.value ?? null,
    value_estimate: over.estimate != null,
    value_as_of: over.estimate?.asOf ?? null,
    best_position: over.pos ?? "ST",
    positions: kv(over.positions),
    attributes: kv(over.attrs),
    roles: over.role ? { positions: [], best: over.role } : null,
  } as unknown as PlayerProfile;
}

const row = (sections: ReturnType<typeof playerSections>, key: string) => sections.flatMap((s) => s.rows).find((r) => r.key === key)!;

describe("who is best in a row", () => {
  it("is the highest number, unless everyone has the same", () => {
    expect(bestIndexes([15, 18, 12])).toEqual([1]);
    expect(bestIndexes([18, 18, 12])).toEqual([0, 1]);
    expect(bestIndexes([15, 15, 15])).toEqual([]);
    expect(bestIndexes([15, null, null])).toEqual([]);
    expect(bestIndexes([null, 9, 14])).toEqual([2]);
  });

  it("holds two to five people", () => {
    expect([MIN_COMPARE, MAX_COMPARE]).toEqual([2, 5]);
  });
});

describe("a value for a player not for sale", () => {
  it("shows the last value the game gave, or the app's estimate as a range", () => {
    const last = player({ uid: 3, name: "C", ca: 170, pa: 175, notForSale: true, value: 86_600_000, estimate: { asOf: "2030-07-10" } });
    const est = player({ uid: 4, name: "D", ca: 170, pa: 175, notForSale: true, value: 49_000_000, estimate: { asOf: null } });
    const s = playerSections([last, est], fmt);
    expect(row(s, "value").text).toEqual(["Not for sale · £86600000", "Not for sale · £32666666.666666668 – £73500000"]);
  });
});

describe("comparing players", () => {
  const a = player({ uid: 1, name: "A", ca: 192, pa: 197, age: 27, value: 216_000_000, wage: 663_000, attrs: { finishing: 18, pace: 15, vision: 12 }, positions: { ST: 20, AML: 18, MC: 8 }, role: { name: "Advanced Forward", position: "ST", score: 18.14 } });
  const b = player({ uid: 2, name: "B", ca: 187, pa: 195, age: 25, notForSale: true, attrs: { finishing: 19, pace: 15, vision: 9 }, positions: { ST: 20, AMC: 14 }, role: { name: "Poacher", position: "ST", score: 17.6 } });
  const s = playerSections([a, b], fmt);

  it("builds a summary with the numbers and the words", () => {
    expect(s[0].title).toBe("Summary");
    expect(row(s, "ca").values).toEqual([192, 187]);
    expect(row(s, "ca").judge).toBe(true);
    expect(row(s, "age").judge).toBe(false);
    expect(row(s, "value").text).toEqual(["£216000000", "Not for sale"]);
    expect(row(s, "wage").text).toEqual(["£663000/wk", null]);
    expect(row(s, "build").text).toEqual([`5' 11" · Right footed`, `5' 11" · Right footed`]);
    expect(row(s, "age").values).toEqual([27, 25]);
    expect(row(s, "age").text).toEqual(["27", "25"]);
    expect(row(s, "position").text).toEqual(["ST", "ST"]);
    expect(row(s, "expires").text[0]).toMatch(/^[A-Za-z]{3} 2030$/);
  });

  it("names the best role and judges it by its score", () => {
    const r = row(s, "best_role");
    expect(r.text).toEqual(["Advanced Forward (ST) 18.14", "Poacher (ST) 17.6"]);
    expect(r.values).toEqual([18.14, 17.6]);
    expect(playerSections([player({ uid: 3, name: "C", ca: 1, pa: 1 })], fmt).some((x) => x.title === "Roles")).toBe(false);
  });

  it("lists each player's top three roles, best first, over every position", () => {
    const rr = (name: string, score: number) => ({ name, score, key: [], preferable: [], unnecessary: [] });
    const withRoles = (uid: number, a: [string, number][], b: [string, number][]) => {
      const p = player({ uid, name: `R${uid}`, ca: 100, pa: 100 });
      const best = [...a.map(([n, s]) => ({ n, s, pos: "ST" })), ...b.map(([n, s]) => ({ n, s, pos: "AMC" }))].sort((x, y) => y.s - x.s)[0];
      (p as unknown as { roles: unknown }).roles = {
        positions: [
          { position: "ST", rating: 20, roles: a.map(([n, s]) => rr(n, s)) },
          { position: "AMC", rating: 14, roles: b.map(([n, s]) => rr(n, s)) },
        ],
        best: { name: best.n, position: best.pos, score: best.s },
      };
      return p;
    };
    const x = withRoles(1, [["Poacher", 17.0], ["Target Man", 15.0]], [["Free Role", 17.8], ["Enganche", 12.0]]);
    const y = withRoles(2, [["Poacher", 16.0]], []);
    const t = playerSections([x, y], fmt);
    expect(row(t, "best_role").text).toEqual(["Free Role (AMC) 17.8", "Poacher (ST) 16"]);
    expect(row(t, "role_2").text).toEqual(["Poacher (ST) 17", null]);
    expect(row(t, "role_3").text).toEqual(["Target Man (ST) 15", null]);
    // only the single best score of all the role rows is highlighted
    expect(row(t, "best_role").bestAt).toEqual([0]);
    expect(row(t, "role_2").bestAt).toEqual([]);
    expect(row(t, "role_3").bestAt).toEqual([]);
  });

  it("orders people by a row: highest first, then lowest first, a person with no number last", () => {
    expect(orderBy([15, null, 18, 12], "desc")).toEqual([2, 0, 3, 1]);
    expect(orderBy([15, null, 18, 12], "asc")).toEqual([3, 0, 2, 1]);
    expect(orderBy([10, 10, 12], "desc")).toEqual([2, 0, 1]); // ties keep their order
    expect(nextSort(null, "ca")).toEqual({ key: "ca", dir: "desc" });
    expect(nextSort({ key: "ca", dir: "desc" }, "ca")).toEqual({ key: "ca", dir: "asc" });
    expect(nextSort({ key: "ca", dir: "asc" }, "ca")).toBe(null);
    expect(nextSort({ key: "ca", dir: "asc" }, "pa")).toEqual({ key: "pa", dir: "desc" });
    expect(isSortable(row(s, "ca"))).toBe(true);
    expect(isSortable(row(s, "age"))).toBe(true);
    expect(isSortable(row(s, "position"))).toBe(false); // words
  });

  it("sorts value and wage by their numbers, and still shows the words", () => {
    const v = row(s, "value");
    expect(v.values).toEqual([216_000_000, null]);
    expect(v.text).toEqual(["£216000000", "Not for sale"]);
    expect(v.judge).toBe(false);
    expect(isSortable(v)).toBe(true);
    const w = row(s, "wage");
    expect(w.values).toEqual([663_000, null]);
    expect(w.text).toEqual(["£663000/wk", null]);
    expect(orderBy(w.values, "desc")).toEqual([0, 1]);
  });

  it("marks the worst only with three or more numbers, and measures the gap to the best", () => {
    expect(worstIndexes([15, 18, 12])).toEqual([2]);
    expect(worstIndexes([15, 12, 12])).toEqual([1, 2]);
    expect(worstIndexes([15, 18])).toEqual([]);
    expect(worstIndexes([15, 15, 15])).toEqual([]);
    expect(worstIndexes([15, null, 18])).toEqual([]);
    expect(baselineDiff(15, 18)).toEqual({ text: "−3", sign: "down" });
    expect(baselineDiff(20, 18)).toEqual({ text: "+2", sign: "up" });
    expect(baselineDiff(18, 18)).toBe(null);
    expect(baselineDiff(17.1, 17.8)).toEqual({ text: "−0.7", sign: "down" });
    expect(baselineDiff(18.5, 17.8)).toEqual({ text: "+0.7", sign: "up" });
    expect(baselineDiff(null, 18)).toBe(null);
    expect(moveToFirst([10, 20, 30], 30)).toEqual([30, 10, 20]);
    expect(moveToFirst([10, 20, 30], 10)).toEqual([10, 20, 30]);
    expect(moveToFirst([10, 20, 30], 99)).toEqual([10, 20, 30]);
  });

  it("measures role gaps to the best role score of all the rows", () => {
    const rr = (name: string, score: number) => ({ name, score, key: [], preferable: [], unnecessary: [] });
    const mk = (uid: number, score: number) => {
      const p = player({ uid, name: `R${uid}`, ca: 100, pa: 100 });
      (p as unknown as { roles: unknown }).roles = { positions: [{ position: "ST", rating: 20, roles: [rr("Poacher", score)] }], best: { name: "Poacher", position: "ST", score } };
      return p;
    };
    const t = playerSections([mk(1, 17.8), mk(2, 16.1)], fmt);
    expect(row(t, "best_role").top).toBe(17.8);
    expect(row(t, "best_role").judge).toBe(false);
  });

  it("shows the projected attributes and roles with At PA, for those who have a projection", () => {
    const mk = (uid: number, finishing: number, projected: number | null) => {
      const p = player({ uid, name: `A${uid}`, ca: 100, pa: 150, attrs: { finishing } });
      (p as unknown as { at_pa: unknown }).at_pa = projected === null ? null : { target: 150, position: "ST", based_on: null, attributes: [{ name: "finishing", value: projected, fixed: false, uncertain: false }], roles: null };
      return p;
    };
    const now = playerSections([mk(1, 10, 16), mk(2, 12, null)], fmt, false);
    const pa = playerSections([mk(1, 10, 16), mk(2, 12, null)], fmt, true);
    expect(row(now, "finishing").values).toEqual([10, 12]);
    expect(row(pa, "finishing").values).toEqual([16, 12]); // the one with no projection stays as he is
    expect(row(pa, "ca").values).toEqual([100, 100]); // the summary stays as it is today
  });

  it("puts personality and the hidden group before positions", () => {
    const p = player({ uid: 1, name: "A", ca: 1, pa: 1, attrs: { consistency: 10 }, positions: { ST: 20 } });
    (p.person as unknown as { personality: unknown }).personality = [{ name: "loyalty", value: 9 }];
    const q = player({ uid: 2, name: "B", ca: 1, pa: 1, attrs: { consistency: 12 }, positions: { ST: 20 } });
    expect(playerSections([p, q], fmt).map((x) => x.title).slice(-3)).toEqual(["Personality", "Hidden", "Positions"]);
  });

  it("lists the attributes of each group that someone has, in the groups' order", () => {
    const tech = s.find((x) => x.title === "Technical")!;
    expect(tech.rows.map((r) => r.label)).toEqual(["Finishing"]);
    expect(row(s, "finishing").values).toEqual([18, 19]);
    expect(row(s, "finishing").scale).toBe("rating");
    expect(s.map((x) => x.title)).toEqual(["Summary", "Roles", "Technical", "Mental", "Physical", "Positions"]);
  });

  it("adds personality and the hidden group as folded, never-judged sections, only when someone has a value", () => {
    expect(s.some((x) => x.title === "Personality" || x.title === "Hidden")).toBe(false);
    const withPers = (uid: number, loyalty: number) => {
      const p = player({ uid, name: `P${uid}`, ca: 100, pa: 100, attrs: { consistency: 14, left_foot: 5 } });
      (p.person as unknown as { personality: { name: string; value: number }[] }).personality = [{ name: "loyalty", value: loyalty }];
      return p;
    };
    const t = playerSections([withPers(1, 12), withPers(2, 18)], fmt);
    const pers = t.find((x) => x.title === "Personality")!;
    expect(pers.collapsed).toBe(true);
    expect(pers.rows[0].values).toEqual([12, 18]);
    expect(pers.rows[0].judge).toBe(false);
    expect(pers.rows[0].scale).toBe("rating");
    const hid = t.find((x) => x.title === "Hidden")!;
    expect(hid.rows.map((r) => r.label)).toEqual(["Consistency"]); // the feet are in the summary
    expect(t.map((x) => x.title).slice(-2)).toEqual(["Personality", "Hidden"]);
  });

  it("includes goalkeeping only when someone is a goalkeeper", () => {
    const keeper = player({ uid: 3, name: "K", ca: 150, pa: 160, pos: "GK", attrs: { reflexes: 17 } });
    expect(playerSections([a, b], fmt).some((x) => x.title === "Goalkeeping")).toBe(false);
    expect(playerSections([a, keeper], fmt).some((x) => x.title === "Goalkeeping")).toBe(true);
  });

  it("lists the positions someone is rated 12 or more at", () => {
    const pos = s.find((x) => x.title === "Positions")!;
    expect(pos.rows.map((r) => r.label)).toEqual(["AML", "AMC", "ST"]); // pitch order, defence to attack
    expect(row(s, "pos.AML").values).toEqual([18, null]);
  });

  it("overlays 3-year forecast attributes and summary CA when view is forecast", () => {
    const young = {
      ...player({ uid: 10, name: "Y", ca: 120, pa: 175, attrs: { finishing: 13 } }),
      at_forecast: {
        target: 148,
        position: "ST",
        based_on: null,
        attributes: [{ name: "finishing", value: 16, fixed: false, uncertain: false }],
        roles: { positions: [], best: { name: "Poacher", position: "ST", score: 15.8 } },
      },
    } as unknown as PlayerProfile;
    const vet = {
      ...player({ uid: 11, name: "V", ca: 160, pa: 175, attrs: { finishing: 17 } }),
      at_forecast: {
        target: 138,
        position: "ST",
        based_on: null,
        attributes: [{ name: "finishing", value: 15, fixed: false, uncertain: false }],
        roles: { positions: [], best: { name: "Poacher", position: "ST", score: 14.5 } },
      },
    } as unknown as PlayerProfile;
    const fc = playerSections([young, vet], fmt, "forecast");
    expect(row(fc, "forecast_ca").values).toEqual([148, 138]);
    expect(row(fc, "finishing").values).toEqual([16, 15]);
    expect(row(fc, "best_role").values).toEqual([15.8, 14.5]);
  });

  it("shows an On loan row only when at least one compared player is on loan", () => {
    const owned = player({ uid: 1, name: "Owned", ca: 140, pa: 150 });
    const base = player({ uid: 2, name: "Loaned", ca: 140, pa: 150 });
    const loaned = {
      ...base,
      person: {
        ...base.person,
        contract: {
          ...base.person.contract,
          loan_from: "Liverpool",
          loan_until: "2027-06-30",
        },
      },
    } as unknown as PlayerProfile;

    expect(playerSections([owned, owned], fmt)[0].rows.find((r) => r.key === "loan")).toBeUndefined();
    const withLoan = playerSections([owned, loaned], fmt);
    expect(row(withLoan, "loan").text).toEqual([null, "From Liverpool · until Jun 2027"]);
  });
});

describe("comparing staff", () => {
  const staff = (uid: number, ca: number, coaching: number): StaffProfile =>
    ({
      person: { uid, name: `S${uid}`, age: 40 + uid, kind: "staff", contract: { wage: 5000, expires: "2031-06-30", job_type: 16 } },
      ca,
      pa: ca,
      home_reputation: 100,
      current_reputation: 200,
      world_reputation: 300,
      preferred_job: null,
      attributes: [{ name: "coaching_attacking", value: coaching }],
    }) as unknown as StaffProfile;

  it("has a summary and the staff attribute groups", () => {
    const s = staffSections([staff(1, 120, 15), staff(2, 90, 18)], fmt);
    expect(s.map((x) => x.title)).toEqual(["Summary", "Coaching"]);
    expect(s[0].rows.find((r) => r.key === "ca")!.values).toEqual([120, 90]);
    expect(s[1].rows[0].values).toEqual([15, 18]);
    expect(s[0].rows.find((r) => r.key === "wage")!.text).toEqual(["£5000/wk", "£5000/wk"]);
  });

  it("uses projected attributes in the PA view for staff who have one", () => {
    const a = { ...staff(1, 120, 14), at_pa: [{ name: "coaching_attacking", value: 19, fixed: false, uncertain: false }] };
    const b = staff(2, 160, 17);
    const s = staffSections([a, b], fmt, true);
    expect(s[1].rows[0].values).toEqual([19, 17]);
    expect(bestIndexes(s[1].rows[0].values)).toEqual([0]);
  });

  it("includes a Jobs section with top jobs in both CA and PA views", () => {
    const job = (id: string, name: string, score: number) => ({
      id,
      name,
      department: "Coaching",
      score,
      is_preferred: false,
      key: [],
      preferable: [],
    });
    const a = {
      ...staff(1, 120, 14),
      jobs: [job("youth_dev", "Head of Youth Development", 15.2), job("coach", "Coach", 14.0)],
      jobs_at_pa: [job("youth_dev", "Head of Youth Development", 17.5), job("coach", "Coach", 15.1)],
    };
    const b = {
      ...staff(2, 160, 17),
      jobs: [job("head_coach", "Head Coach", 16.4)],
      jobs_at_pa: [],
    };
    const now = staffSections([a, b], fmt, false);
    expect(now.map((x) => x.title)).toEqual(["Summary", "Jobs", "Coaching"]);
    expect(row(now, "best_job").text).toEqual(["Head of Youth Development 15.2", "Head Coach 16.4"]);
    expect(row(now, "best_job").bestAt).toEqual([1]);

    const pa = staffSections([a, b], fmt, true);
    expect(row(pa, "best_job").text).toEqual(["Head of Youth Development 17.5", "Head Coach 16.4"]);
    expect(row(pa, "best_job").bestAt).toEqual([0]);
  });

  it("leaves player age cell null (rendered as dash) when age is missing, keeping position separate", () => {
    const s = playerSections([player({ uid: 1, name: "A", ca: 150, pa: 170, age: null })], fmt);
    expect(row(s, "age").values).toEqual([null]);
    expect(row(s, "age").text).toEqual([null]);
    expect(row(s, "position").text).toEqual(["ST"]);
  });
});

describe("traits in a comparison", () => {
  it("has a row per trait anyone has, shared ones first and picked out, the rest by how many have them", () => {
    const [s] = traitsSection([
      { traits: ["curls_ball", "shoots_with_power", "tries_tricks"] },
      { traits: ["shoots_with_power", "tries_tricks"] },
      { traits: ["tries_tricks", "dives_into_tackles", "shoots_with_power"] },
    ]);
    expect(s.title).toBe("Traits");
    expect(s.rows.map((r) => r.label)).toEqual(["Tries Tricks", "Shoots With Power", "Curls Ball", "Dives Into Tackles"]);
    expect(s.rows.map((r) => r.shared)).toEqual([true, true, false, false]);
    expect(s.rows[2].text).toEqual(["✓", null, null]);
    // a check row: never judged, never sortable
    expect(s.rows.every((r) => r.check && !r.judge && !isSortable(r))).toBe(true);
  });

  it("is left out when nobody has a trait, and shares nothing with one person", () => {
    expect(traitsSection([{ traits: [] }, { traits: [] }])).toEqual([]);
    expect(traitsSection([{ traits: ["curls_ball"] }])[0].rows[0].shared).toBe(false);
  });
});
