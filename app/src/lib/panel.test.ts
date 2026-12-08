import { describe, expect, it } from "vitest";
import type { FieldDef, Filter } from "../bindings";
import { activeCount, buildSections, clearSection, DEFAULT_OPEN, isOpen, isOpenMap, QUICK_SECTION, sectionOfField, SHORTLIST_SECTION } from "./panel";

const d = (key: string, kind: FieldDef["kind"] = "number", group = "g"): FieldDef => ({ key, label: key, kind, group });
const CATALOGUE: FieldDef[] = [
  d("name", "text"), d("age"), d("nation", "text"), d("female", "bool"), d("height"),
  d("ca"), d("pa"), d("best_position", "text"), d("current_reputation"),
  d("club", "text"), d("value"), d("wage"), d("expires", "date"),
  d("listing", "text"), d("transfer_listed", "bool"), d("listed_for_loan", "bool"), d("listed_by_request", "bool"),
  d("attr.finishing"), d("attr.corners"), d("attr.pace"), d("pos.ST"), d("personality.ambition", "number", "Personality"),
  d("morale"), d("squad_number"),
  d("kind", "text"), d("club_uid"), d("team_type"), d("nation_code", "text"), d("pos.SW"), d("left_foot"),
];
const f = (field: string, op: Filter["op"], value: Filter["value"]): Filter => ({ field, op, value });

describe("panel sections", () => {
  const sections = buildSections(CATALOGUE);
  const titles = sections.map((s) => s.title);
  const keysOf = (t: string) => sections.find((s) => s.title === t)?.defs.map((x) => x.key) ?? [];

  it("follow the order of the sheet, leaving out the empty ones", () => {
    expect(titles).toEqual(["Player", "Ability", "Contract", "Availability", "Reputation", "Technical", "Set Pieces", "Physical", "Position ratings", "Personality", "More"]);
  });

  it("clubs roles under Ability instead of making a separate section or leaking into More", () => {
    const withRoles = [...CATALOGUE, d("role.Poacher", "number", "Roles")];
    const roleSections = buildSections(withRoles);
    expect(roleSections.map((s) => s.title)).not.toContain("Roles");
    expect(roleSections.find((s) => s.title === "More")?.defs.map((x) => x.key)).not.toContain("role.Poacher");
    expect(sectionOfField(roleSections, "role.Poacher")).toBe("Ability");
  });

  it("clubs staff job ratings and willingness under Job instead of leaking into More", () => {
    const staffCat: FieldDef[] = [
      d("preferred_job"), d("job_type"), d("best_job", "text"), d("best_job_score"),
      d("job.set_pieces", "number", "Job Ratings"),
      d("job_pa.set_pieces", "number", "Job Ratings (PA)"),
      d("will.set_pieces", "number", "Job Willingness"),
    ];
    const staffSections = buildSections(staffCat, "staff");
    expect(staffSections.find((s) => s.title === "More")?.defs ?? []).toHaveLength(0);
    expect(staffSections.find((s) => s.title === "Contract")?.defs.map((x) => x.key)).toEqual(["job_type"]);
    expect(sectionOfField(staffSections, "job.set_pieces")).toBe("Job");
    expect(sectionOfField(staffSections, "will.set_pieces")).toBe("Job");
  });

  it("put each field where the sheet did", () => {
    // gender is not in the panel: it is the global setting in the top bar
    expect(keysOf("Player")).toEqual(["name", "age", "nation", "height"]);
    expect(keysOf("Availability")).toEqual(["listing", "listed_by_request"]);
    expect(keysOf("Set Pieces")).toEqual(["attr.corners"]);
    expect(keysOf("Technical")).toEqual(["attr.finishing"]);
  });

  it("keep the fields that are not offered out of every section", () => {
    const all = sections.flatMap((s) => s.defs.map((x) => x.key));
    for (const hidden of ["kind", "club_uid", "team_type", "nation_code", "pos.SW", "left_foot", "transfer_listed", "listed_for_loan"]) {
      expect(all, hidden).not.toContain(hidden);
    }
    expect(keysOf("More")).toEqual(["morale", "squad_number"]);
  });

  it("show every field exactly once", () => {
    const all = sections.flatMap((s) => s.defs.map((x) => x.key));
    expect(new Set(all).size).toBe(all.length);
  });
});

describe("active filters per section", () => {
  const sections = buildSections(CATALOGUE);
  const section = (t: string) => sections.find((s) => s.title === t)!;

  it("count a field once however many conditions it has", () => {
    const filters = [f("age", "gte", 16), f("age", "lte", 21), f("name", "contains", "a"), f("ca", "gte", 100)];
    expect(activeCount(section("Player"), filters)).toBe(2);
    expect(activeCount(section("Ability"), filters)).toBe(1);
    expect(activeCount(section("Contract"), filters)).toBe(0);
  });

  it("count the transfer and loan flags under Listed for", () => {
    expect(activeCount(section("Availability"), [f("listing", "in", ["loan", "both"])])).toBe(1);
    expect(activeCount(section("Availability"), [f("transfer_listed", "eq", true), f("listed_for_loan", "eq", true)])).toBe(1);
    expect(sectionOfField(sections, "transfer_listed")).toBe("Availability");
  });

  it("find the section of a field, or none", () => {
    expect(sectionOfField(sections, "attr.pace")).toBe("Physical");
    expect(sectionOfField(sections, "pos.ST")).toBe("Position ratings");
    expect(sectionOfField(sections, "nope")).toBeNull();
    expect(sectionOfField(sections, "kind")).toBeNull();
  });

  it("clear one section and leave the rest", () => {
    const filters = [f("age", "gte", 16), f("ca", "gte", 100), f("age", "lte", 21), f("club", "contains", "Ars")];
    expect(clearSection(filters, section("Player"))).toEqual([f("ca", "gte", 100), f("club", "contains", "Ars")]);
    expect(clearSection(filters, section("Technical"))).toEqual(filters);
  });
});

describe("panel sections for staff", () => {
  const STAFF: FieldDef[] = [
    d("name", "text"), d("age"), d("nation", "text"), d("female", "bool"), d("nation_code", "text"),
    d("ca"), d("pa"), d("current_reputation"), d("world_reputation"), d("home_reputation"),
    d("preferred_job"), d("job_type"), d("job.head_coach", "number", "Job Ratings"),
    d("has_contract", "bool"), d("club", "text"), d("club_uid"), d("division", "text"), d("wage"), d("expires", "date"),
    d("attr.coaching_attacking"), d("attr.determination"), d("attr.judging_player_ability"), d("attr.physiotherapy"), d("attr.patience"),
    d("personality.ambition", "number", "Personality"),
  ];
  const sections = buildSections(STAFF, "staff");
  const keysOf = (t: string) => sections.find((s) => s.title === t)?.defs.map((x) => x.key) ?? [];

  it("has a Person, Ability, Job, Contract and Reputation section, then the staff attribute groups, and no player sections", () => {
    const titles = sections.map((s) => s.title);
    expect(titles.slice(0, 5)).toEqual(["Person", "Ability", "Job", "Contract", "Reputation"]);
    expect(titles).toContain("Coaching");
    expect(titles).toContain("Knowledge");
    for (const player of ["Player", "Availability", "Position ratings", "Technical"]) expect(titles).not.toContain(player);
  });

  it("lists the attributes as the staff profile does: Personality after Knowledge, Hidden last", () => {
    const titles = sections.map((s) => s.title);
    const order = ["Coaching", "Mental", "Knowledge", "Personality", "Medical", "Scouting", "Hidden"];
    expect(titles.filter((t) => order.includes(t))).toEqual(order.filter((t) => titles.includes(t)));
    expect(titles.indexOf("Personality")).toBe(titles.indexOf("Knowledge") + 1);
    expect(keysOf("Hidden")).toEqual(["attr.patience"]);
  });

  it("puts each field in the right section", () => {
    expect(keysOf("Person")).toEqual(["name", "age", "nation"]);
    expect(keysOf("Job")).toEqual(["staff_job"]);
    expect(keysOf("Contract")).toEqual(["job_type", "club", "division", "has_contract", "wage", "expires"]);
    expect(keysOf("Coaching")).toContain("attr.coaching_attacking");
    expect(keysOf("Mental")).toContain("attr.determination");
  });

  it("does not offer the hidden fields, and leaves nothing behind in More that has a place", () => {
    const all = sections.flatMap((s) => s.defs.map((x) => x.key));
    expect(all).not.toContain("female");
    expect(all).not.toContain("nation_code");
    expect(all).not.toContain("club_uid");
    expect(keysOf("More")).not.toContain("ca");
  });

  it("leaves the player sections as they were", () => {
    expect(buildSections(CATALOGUE).map((s) => s.title)).toEqual(buildSections(CATALOGUE, "player").map((s) => s.title));
  });
});

describe("open and folded sections", () => {
  it("start with quick filters, player (or person, for staff) and ability open", () => {
    expect(DEFAULT_OPEN).toEqual([QUICK_SECTION, "Player", "Person", "Ability", "Club", "Squad"]);
    expect(isOpen({}, "Player")).toBe(true);
    expect(isOpen({}, "Person")).toBe(true);
    expect(isOpen({}, "Mental")).toBe(false);
  });

  it("follow what the user chose, over the default", () => {
    expect(isOpen({ Player: false, Mental: true }, "Player")).toBe(false);
    expect(isOpen({ Player: false, Mental: true }, "Mental")).toBe(true);
    expect(isOpen({ Player: false }, "Ability")).toBe(true);
  });

  it("read back a stored map, and refuse anything else", () => {
    expect(isOpenMap({ Player: true })).toBe(true);
    expect(isOpenMap({})).toBe(true);
    expect(isOpenMap({ Player: "yes" })).toBe(false);
    expect(isOpenMap([true])).toBe(false);
    expect(isOpenMap(null)).toBe(false);
  });
});

describe("panel sections for clubs", () => {
  const club = [
    d("club_uid"), d("name", "text"), d("short_name", "text"), d("division", "text"), d("reputation"),
    d("first_team_players"), d("first_team_avg_ca"), d("first_team_avg_pa"), d("first_team_avg_age"), d("head_coach", "text"),
    d("nation", "text"), d("professional_status"), d("balance"), d("training_facilities"), d("youth_facilities"),
    d("academy_coaching"), d("youth_recruitment"), d("captain", "text"), d("reputation_level"),
    d("transfer_available"), d("transfer_budget"), d("wage_budget"), d("wage_payroll"),
  ];

  it("are a Club and a Squad section, with nothing else", () => {
    const sections = buildSections(club, "club");
    expect(sections.map((s) => [s.title, s.defs.map((x) => x.key)])).toEqual([
      ["Club", ["name", "nation", "division", "reputation", "reputation_level", "professional_status", "head_coach", "captain"]],
      ["Squad", ["first_team_players", "first_team_avg_ca", "first_team_avg_pa", "first_team_avg_age"]],
      ["Facilities", ["training_facilities", "youth_facilities", "academy_coaching", "youth_recruitment"]],
      ["Finances", ["balance", "transfer_available", "transfer_budget", "wage_budget", "wage_payroll"]],
    ]);
  });
});

describe("the Shortlists section", () => {
  const f = (key: string, label: string, kind: FieldDef["kind"], group = "g"): FieldDef => ({ key, label, kind, group });
  const defs: FieldDef[] = [
    f("name", "Name", "text"),
    f("note", "Note", "text", "Shortlist"),
    f("shortlisted", "On a shortlist", "bool", "Shortlist"),
    f("list.3", "Shortlist", "bool", "Shortlists"),
    f("list.7", "January targets", "bool", "Shortlists"),
  ];
  it("holds on any list, each list in order, then the note, for players and staff", () => {
    for (const subject of ["player", "staff"] as const) {
      const s = buildSections(defs, subject).find((x) => x.title === SHORTLIST_SECTION);
      expect(s?.defs.map((d) => d.key)).toEqual(["shortlisted", "list.3", "list.7", "note"]);
    }
  });
  it("is left out when the field list has none of it", () => {
    expect(buildSections([f("name", "Name", "text")]).some((s) => s.title === SHORTLIST_SECTION)).toBe(false);
  });
});

describe("International and Traits sections", () => {
  const withIntl = [
    ...CATALOGUE,
    d("intl_nation", "text", "International"), d("caps", "number", "International"), d("intl_goals", "number", "International"),
    d("youth_caps", "number", "International"), d("youth_goals", "number", "International"),
    { key: "traits", label: "Traits", kind: "text" as const, group: "Traits" },
    d("shortlisted", "bool", "Shortlist"),
    { key: "trait.curls_ball", label: "Curls Ball", kind: "bool" as const, group: "Traits" },
  ];
  const sections = buildSections(withIntl);
  const keysOf = (t: string) => sections.find((s) => s.title === t)?.defs.map((x) => x.key) ?? [];

  it("puts the international record together after Availability", () => {
    expect(keysOf("International")).toEqual(["intl_nation", "caps", "intl_goals", "youth_caps", "youth_goals"]);
    const titles = sections.map((s) => s.title);
    expect(titles.indexOf("International")).toBe(titles.indexOf("Availability") + 1);
  });

  it("gives the one traits field its own section, above Technical and out of More", () => {
    expect(keysOf("Traits")).toEqual(["traits"]);
    const titles = sections.map((s) => s.title);
    // Shortlists, then Reputation, then Traits, above the attribute sections
    expect(titles.indexOf("Reputation")).toBe(titles.indexOf("Shortlists") + 1);
    expect(titles.indexOf("Traits")).toBe(titles.indexOf("Reputation") + 1);
    expect(titles.indexOf("Technical")).toBe(titles.indexOf("Traits") + 1);
    expect(keysOf("More")).not.toContain("traits");
    expect(sections.flatMap((s) => s.defs.map((x) => x.key))).not.toContain("trait.curls_ball");
    expect(sectionOfField(sections, "trait.curls_ball")).toBe("Traits");
    expect(sectionOfField(sections, "traits")).toBe("Traits");
    expect(activeCount(sections.find((s) => s.title === "Traits")!, [f("traits", "contains", ["curls_ball", "!stops_play"])])).toBe(1);
  });

  it("has no traits section for staff", () => {
    const staff = buildSections(withIntl, "staff").map((s) => s.title);
    expect(staff).not.toContain("Traits");
  });
});
