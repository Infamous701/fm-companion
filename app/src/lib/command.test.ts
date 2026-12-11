import { describe, expect, it } from "vitest";
import type { FieldDef } from "../bindings";
import { completionStart, mergeFilters, suggestForLine, parseCommand, resolveField, suggestFields, tokenize, traitCompletion, withTraitCompleted } from "./command";
import { DEFAULT_MONEY, type MoneySetting } from "./money";

// Field definitions shaped like the backend's catalogue for players.
const d = (key: string, label: string, kind: FieldDef["kind"], group = "g"): FieldDef => ({ key, label, kind, group });
const DEFS: FieldDef[] = [
  d("name", "Name", "text"),
  d("age", "Age", "number"),
  d("height", "Height (cm)", "number"),
  d("nation", "Nation", "text"),
  d("nation_code", "Nation code", "text"),
  d("ca", "Current ability", "number"),
  d("pa", "Potential ability", "number"),
  d("current_reputation", "Current reputation", "number"),
  d("best_position", "Best position", "text"),
  d("has_contract", "Has a contract", "bool"),
  d("club", "Club", "text"),
  d("club_uid", "Club id (internal)", "number"),
  d("division", "Division", "text"),
  d("value", "Value, pounds (unverified)", "number"),
  d("wage", "Weekly wage, pounds", "number"),
  d("expires", "Contract expires", "date"),
  d("transfer_listed", "Transfer listed", "bool"),
  d("listed_by_request", "Listed by request", "bool"),
  d("listed_for_loan", "Listed for loan", "bool"),
  d("listing", "Listed for", "text"),
  ...["finishing", "first_touch", "off_the_ball", "composure", "anticipation", "acceleration", "pace", "stamina", "natural_fitness", "corners", "concentration"].map(
    (a) => d(`attr.${a}`, a.replace(/_/g, " "), "number", "Attributes"),
  ),
  d("pos.ST", "ST", "number", "Positions"),
  d("pos.AML", "AML", "number", "Positions"),
  d("personality.ambition", "ambition (hidden)", "number", "Personality"),
];
const gbp: MoneySetting = { currency: "GBP", rates: { GBP: 1, EUR: 1.15, USD: 1.32 }, period: "week" };
const key = (w: string) => {
  const r = resolveField(w, DEFS);
  return "def" in r ? r.def.key : r.error;
};

describe("field names", () => {
  it("are found by key, label, initials, a unique start, or a common name", () => {
    expect(key("pa")).toBe("pa");
    expect(key("Current ability")).toBe("ca");
    expect(key("ca")).toBe("ca");
    expect(key("fin")).toBe("attr.finishing");
    expect(key("otb")).toBe("attr.off_the_ball");
    expect(key("ft")).toBe("attr.first_touch");
    expect(key("acc")).toBe("attr.acceleration");
    expect(key("pace")).toBe("attr.pace");
    expect(key("st")).toBe("pos.ST");
    expect(key("pos")).toBe("best_position");
    expect(key("listed")).toBe("listing");
    expect(key("club")).toBe("club"); // not club_uid
    expect(key("ambition")).toBe("personality.ambition");
  });

  it("read rep as a club's reputation in the club field list, not as ambiguous with its level", () => {
    const clubDefs: FieldDef[] = [
      { key: "reputation", label: "Reputation", group: "Club", kind: "number" },
      { key: "reputation_level", label: "Reputation level", group: "Club", kind: "number" },
    ];
    const r = resolveField("rep", clubDefs);
    expect("def" in r && r.def.key).toBe("reputation");
    // a person's field list still means current reputation
    expect(key("rep")).toBe("current_reputation");
    // the Clubs screen's tip: "rep 8000- col short_name"
    const p = parseCommand("rep 8000- col short_name", [...clubDefs, { key: "short_name", label: "Short name", group: "Club", kind: "text" }], gbp);
    expect(p.errors).toEqual([]);
    expect(p.filters).toEqual([{ field: "reputation", op: "gte", value: 8000 }]);
    expect(p.columns).toEqual(["short_name"]);
  });

  it("say what an ambiguous start could mean", () => {
    expect(key("nat")).toMatch(/could mean .*nation.*natural_fitness/);
    expect(key("co")).toMatch(/could mean/);
    expect(key("zzz")).toBe('no field is called "zzz"');
  });

  it("are suggested as you type, closest first", () => {
    expect(suggestFields("fin", DEFS).map((x) => x.key)).toEqual(["attr.finishing"]);
    expect(suggestFields("co", DEFS).map((x) => x.key)).toEqual(
      expect.arrayContaining(["attr.composure", "attr.corners", "attr.concentration"]),
    );
    expect(suggestFields("", DEFS)).toEqual([]);
  });
});

describe("the command line", () => {
  it("keeps quoted text together", () => {
    expect(tokenize(`club "real madrid" pa>=150`)).toEqual(["club", "real madrid", "pa>=150"]);
    expect(tokenize(`club:"real madrid"`)).toEqual(["club:real madrid"]);
  });

  it("reads ten filters from one line", () => {
    const p = parseCommand("pa 150- age -21 fin 15 otb 15 comp 13 ant 14 acc 14 pace>=15 club arsenal pos st,aml contract", DEFS, gbp);
    expect(p.errors).toEqual([]);
    expect(p.filters).toEqual([
      { field: "pa", op: "gte", value: 150 },
      { field: "age", op: "lte", value: 21 },
      { field: "attr.finishing", op: "gte", value: 15 },
      { field: "attr.off_the_ball", op: "gte", value: 15 },
      { field: "attr.composure", op: "gte", value: 13 },
      { field: "attr.anticipation", op: "gte", value: 14 },
      { field: "attr.acceleration", op: "gte", value: 14 },
      { field: "attr.pace", op: "gte", value: 15 },
      { field: "club", op: "contains", value: "arsenal" },
      { field: "best_position", op: "in", value: ["ST", "AML"] },
      { field: "has_contract", op: "eq", value: true },
    ]);
  });

  it("reads ranges, operators and spaced operators", () => {
    expect(parseCommand("age 16-21", DEFS, gbp).filters).toEqual([
      { field: "age", op: "gte", value: 16 },
      { field: "age", op: "lte", value: 21 },
    ]);
    expect(parseCommand("ca 140..160", DEFS, gbp).filters).toHaveLength(2);
    expect(parseCommand("pa > 150", DEFS, gbp).filters).toEqual([{ field: "pa", op: "gte", value: 151 }]);
    expect(parseCommand("age<20", DEFS, gbp).filters).toEqual([{ field: "age", op: "lte", value: 19 }]);
    expect(parseCommand("ca=150", DEFS, gbp).filters).toEqual([{ field: "ca", op: "eq", value: 150 }]);
    expect(parseCommand("club!=Arsenal", DEFS, gbp).filters).toEqual([{ field: "club", op: "ne", value: "Arsenal" }]);
    expect(parseCommand("pos st", DEFS, gbp).filters).toEqual([{ field: "best_position", op: "eq", value: "ST" }]);
    expect(parseCommand("st 15", DEFS, gbp).filters).toEqual([{ field: "pos.ST", op: "gte", value: 15 }]);
  });

  it("reads money in the chosen currency, and dates", () => {
    expect(parseCommand("value -5m", DEFS, DEFAULT_MONEY).filters).toEqual([{ field: "value", op: "lte", value: 4_295_164 }]);
    expect(parseCommand("wage 10k-20k", DEFS, gbp).filters).toEqual([
      { field: "wage", op: "gte", value: 10_000 },
      { field: "wage", op: "lte", value: 20_000 },
    ]);
    expect(parseCommand("expires 2031-06-30", DEFS, gbp).filters).toEqual([{ field: "expires", op: "lte", value: "2031-06-30" }]);
    expect(parseCommand("expires 2030-01-01..2031-06-30", DEFS, gbp).filters).toEqual([
      { field: "expires", op: "gte", value: "2030-01-01" },
      { field: "expires", op: "lte", value: "2031-06-30" },
    ]);
    expect(parseCommand("expires 2030-02-30", DEFS, gbp)).toMatchObject({
      filters: [],
      errors: ["Contract expires: not a valid calendar date"],
    });
    expect(parseCommand("expires 2031-06-30..2030-01-01", DEFS, gbp)).toMatchObject({
      filters: [],
      errors: ["Contract expires: the start date is after the end date"],
    });
    expect(parseCommand("expires ..", DEFS, gbp)).toMatchObject({
      filters: [],
      errors: ["Contract expires: a value is missing"],
    });
  });

  it("reads several text values: any of them for names, exact for nations", () => {
    expect(parseCommand("club arsenal,chelsea", DEFS, gbp).filters).toEqual([{ field: "club", op: "contains", value: ["arsenal", "chelsea"] }]);
  });

  it("reads yes/no fields alone, with yes or no, or negated", () => {
    expect(parseCommand("contract", DEFS, gbp).filters).toEqual([{ field: "has_contract", op: "eq", value: true }]);
    expect(parseCommand("!contract", DEFS, gbp).filters).toEqual([{ field: "has_contract", op: "eq", value: false }]);
    expect(parseCommand("not listed", DEFS, gbp).filters).toEqual([{ field: "listing", op: "in", value: ["none"] }]);
    expect(parseCommand("contract no pa 150", DEFS, gbp).filters).toEqual([
      { field: "has_contract", op: "eq", value: false },
      { field: "pa", op: "gte", value: 150 },
    ]);
  });

  it("reads listing: transfer, loan, either, neither", () => {
    const f = (line: string) => parseCommand(line, DEFS, gbp);
    const listing = (...v: string[]) => [{ field: "listing", op: "in", value: v }];
    // on its own, "listed" is listed for either
    expect(f("listed").filters).toEqual(listing("transfer", "loan", "both"));
    expect(f("listed transfer").filters).toEqual(listing("transfer", "both"));
    expect(f("listed loan").filters).toEqual(listing("loan", "both"));
    expect(f("listed transfer,loan").filters).toEqual(listing("transfer", "loan", "both"));
    expect(f("listed none").filters).toEqual(listing("none"));
    expect(f("listed=loan").filters).toEqual(listing("loan", "both"));
    expect(f("!listed").filters).toEqual(listing("none"));
    expect(f("not listed").filters).toEqual(listing("none"));
    // "loan" and "transfer" stand on their own; negated they mean everything but that
    expect(f("loan").filters).toEqual(listing("loan", "both"));
    expect(f("transfer").filters).toEqual(listing("transfer", "both"));
    expect(f("!loan").filters).toEqual(listing("none", "transfer"));
    expect(f("not transfer").filters).toEqual(listing("none", "loan"));
    // and combine with other terms, without swallowing the next field
    expect(f("loan age -19 ca 60-").filters).toEqual([
      ...listing("loan", "both"),
      { field: "age", op: "lte", value: 19 },
      { field: "ca", op: "gte", value: 60 },
    ]);
    expect(f("listed pa 150-").filters).toEqual([...listing("transfer", "loan", "both"), { field: "pa", op: "gte", value: 150 }]);
    // a word it does not know is taken as the next field, and reported as one
    const odd = f("listed swap");
    expect(odd.filters).toEqual(listing("transfer", "loan", "both"));
    expect(odd.errors).toEqual(['no field is called "swap"']);
    // an unknown value after an operator is reported as a listing value
    expect(f("listed=swap").errors).toEqual(['Listed for: use transfer, loan, both or none (not "swap")']);
  });

  it("has no gender term (gender is the global setting)", () => {
    const f = (line: string) => parseCommand(line, DEFS, gbp);
    expect(f("women").filters).toEqual([]);
    expect(f("women").errors).toEqual(['no field is called "women"']);
    expect(f("gender male").filters).toEqual([]);
    expect(f("gender male").errors).toHaveLength(1);
    expect(f("height 180-190").filters).toEqual([
      { field: "height", op: "gte", value: 180 },
      { field: "height", op: "lte", value: 190 },
    ]);
    expect(f("height 6'2").filters).toEqual([{ field: "height", op: "gte", value: 188 }]);
    expect(f(`height 6' 2"`).filters).toEqual([{ field: "height", op: "gte", value: 188 }]);
    expect(f("height 5'10-6'4").filters).toEqual([
      { field: "height", op: "gte", value: 178 },
      { field: "height", op: "lte", value: 193 },
    ]);
  });

  it("reports what it cannot read and keeps the rest", () => {
    const p = parseCommand(`club "real madrid" zzz 4 pa lots age`, DEFS, gbp);
    expect(p.filters).toEqual([{ field: "club", op: "contains", value: "real madrid" }]);
    expect(p.errors).toEqual(['no field is called "zzz"', "Potential ability: enter a number", "Age: a value is missing"]);
  });

  it("parses role and rolepa filters and col role:<name> without colliding with other fields", () => {
    const withRoles: FieldDef[] = [
      ...DEFS,
      { key: "role.Poacher", label: "Poacher", group: "Roles", kind: "number" },
      { key: "role.Advanced Playmaker", label: "Advanced Playmaker", group: "Roles", kind: "number" },
      { key: "role.Inside Forward", label: "Inside Forward", group: "Roles", kind: "number" },
      { key: "role.Ball-Playing Centre-Back", label: "Ball-Playing Centre-Back", group: "Roles", kind: "number" },
    ];
    expect(parseCommand("role ap 17", withRoles, gbp)).toEqual({
      filters: [{ field: "role.Advanced Playmaker", op: "gte", value: 17 }],
      columns: [],
      errors: [],
    });
    expect(parseCommand('role "inside forward" 16-18', withRoles, gbp)).toEqual({
      filters: [
        { field: "role.Inside Forward", op: "gte", value: 16 },
        { field: "role.Inside Forward", op: "lte", value: 18 },
      ],
      columns: [],
      errors: [],
    });
    expect(parseCommand("rolepa poacher >=18.5 col role:bpcb", withRoles, gbp)).toEqual({
      filters: [{ field: "role_pa.Poacher", op: "gte", value: 18.5 }],
      columns: ["role.Ball-Playing Centre-Back"],
      errors: [],
    });
    expect(parseCommand("role nope 15", withRoles, gbp).errors).toEqual(['Role: no role is called "nope"']);
  });
});

describe("adding to the filters", () => {
  it("replaces a filter on the same field and condition, and keeps the others", () => {
    const now = [
      { field: "pa", op: "gte" as const, value: 140 },
      { field: "age", op: "lte" as const, value: 23 },
      { field: "club", op: "contains" as const, value: "ars" },
    ];
    const out = mergeFilters(now, [
      { field: "pa", op: "gte", value: 160 },
      { field: "age", op: "gte", value: 18 },
      { field: "club", op: "eq", value: "Arsenal" },
    ]);
    expect(out).toEqual([
      { field: "pa", op: "gte", value: 160 },
      { field: "age", op: "lte", value: 23 },
      { field: "club", op: "eq", value: "Arsenal" },
      { field: "age", op: "gte", value: 18 },
    ]);
  });
});

describe("columns to show (col ...)", () => {
  const cols = (line: string) => parseCommand(line, DEFS, gbp);
  it("reads a comma list of fields, in the order typed", () => {
    const p = cols("col fin,otb,pace");
    expect(p.columns).toEqual(["attr.finishing", "attr.off_the_ball", "attr.pace"]);
    expect(p.filters).toEqual([]);
    expect(p.errors).toEqual([]);
  });
  it("takes the other spellings of the word, glued or not", () => {
    for (const line of ["col:fin,pace", "cols=fin,pace", "columns fin,pace", "column: fin,pace", "COL fin,pace"]) {
      expect(cols(line).columns).toEqual(["attr.finishing", "attr.pace"]);
    }
  });
  it("finds fields the way a filter does: a start, initials, a position", () => {
    expect(cols("col fin,otb,st").columns).toEqual(["attr.finishing", "attr.off_the_ball", "pos.ST"]);
  });
  it("sits among filters", () => {
    const p = cols("pa 150- col fin,pace age -21");
    expect(p.filters.map((f) => f.field)).toEqual(["pa", "age"]);
    expect(p.columns).toEqual(["attr.finishing", "attr.pace"]);
    expect(p.errors).toEqual([]);
  });
  it("carries on after a comma and a space", () => {
    expect(cols("col fin, pace").columns).toEqual(["attr.finishing", "attr.pace"]);
  });
  it("keeps quoted names with spaces", () => {
    expect(cols('col "off the ball",pace').columns).toEqual(["attr.off_the_ball", "attr.pace"]);
  });
  it("lists a field once, and leaves out Name (it is always a column)", () => {
    expect(cols("col name,fin,fin,finishing").columns).toEqual(["attr.finishing"]);
  });
  it("says what is wrong, and keeps the fields that were fine", () => {
    const p = cols("col fin,zzz");
    expect(p.columns).toEqual(["attr.finishing"]);
    expect(p.errors).toEqual(['Columns: no field is called "zzz"']);
    expect(cols("col").errors).toEqual(["Columns: name the fields, for example col fin,dri,pac"]);
    expect(cols("col:").errors).toHaveLength(1);
  });
  it("is not a column term when negated", () => {
    const p = cols("!col fin");
    expect(p.columns).toEqual([]);
    expect(p.errors.length).toBeGreaterThan(0);
  });
});

describe("shortlists (short ...)", () => {
  const withLists: FieldDef[] = [
    ...DEFS,
    d("shortlisted", "On a shortlist", "bool", "Shortlist"),
    d("note", "Note", "text", "Shortlist"),
    d("list.3", "Shortlist", "bool", "Shortlists"),
    d("list.7", "January targets", "bool", "Shortlists"),
  ];
  const parse = (line: string) => parseCommand(line, withLists, gbp);

  it("reads short as on any list, and !short as on none", () => {
    expect(parse("short").filters).toEqual([{ field: "shortlisted", op: "eq", value: true }]);
    expect(parse("shortlist").filters).toEqual([{ field: "shortlisted", op: "eq", value: true }]);
    expect(parse("!short").filters).toEqual([{ field: "shortlisted", op: "eq", value: false }]);
    expect(parse("short no").filters).toEqual([{ field: "shortlisted", op: "eq", value: false }]);
    expect(parse("short age -21").filters).toEqual([
      { field: "shortlisted", op: "eq", value: true },
      { field: "age", op: "lte", value: 21 },
    ]);
  });

  it("reads short:name as on that list, with a unique start or quotes", () => {
    expect(parse("short:january").filters).toEqual([{ field: "list.7", op: "eq", value: true }]);
    expect(parse('short:"january targets"').filters).toEqual([{ field: "list.7", op: "eq", value: true }]);
    expect(parse("short:jan pa 150-").filters).toEqual([
      { field: "list.7", op: "eq", value: true },
      { field: "pa", op: "gte", value: 150 },
    ]);
    expect(parse("!short:jan").filters).toEqual([{ field: "list.7", op: "eq", value: false }]);
    expect(parse("short != jan").filters).toEqual([{ field: "list.7", op: "eq", value: false }]);
    expect(parse("short:yes").filters).toEqual([{ field: "shortlisted", op: "eq", value: true }]);
  });

  it("says when no list has that name", () => {
    const p = parse("short:wonderkids");
    expect(p.filters).toEqual([]);
    expect(p.errors).toEqual(['Shortlist: there is no shortlist called "wonderkids"']);
  });

  it("reads a note as text", () => {
    expect(parse("note loan").filters).toEqual([{ field: "note", op: "contains", value: "loan" }]);
  });

  it("supports quick-filter shorthands (wonderkids, free, expiring, myteam, !myteam)", () => {
    const ctx = { today: "2030-06-21", myClubUid: 100 };
    expect(parseCommand("wonderkids pos st", DEFS, DEFAULT_MONEY, ctx).filters).toEqual([
      { field: "age", op: "lte", value: 20 },
      { field: "pa", op: "gte", value: 150 },
      { field: "best_position", op: "eq", value: "ST" },
    ]);
    expect(parseCommand("free", DEFS, DEFAULT_MONEY, ctx).filters).toEqual([{ field: "has_contract", op: "eq", value: false }]);
    expect(parseCommand("!free", DEFS, DEFAULT_MONEY, ctx).filters).toEqual([{ field: "has_contract", op: "eq", value: true }]);
    expect(parseCommand("expiring", DEFS, DEFAULT_MONEY, ctx).filters).toEqual([
      { field: "expires", op: "between", value: ["2030-06-21", "2031-06-21"] },
    ]);
    expect(parseCommand("myteam", DEFS, DEFAULT_MONEY, ctx).filters).toEqual([{ field: "club_uid", op: "eq", value: 100 }]);
    expect(parseCommand("!myteam", DEFS, DEFAULT_MONEY, ctx).filters).toEqual([{ field: "club_uid", op: "ne", value: 100 }]);
    expect(parseCommand("myteam", DEFS, DEFAULT_MONEY, { today: "", myClubUid: null }).errors).toHaveLength(1);
    expect(parseCommand("expiring", DEFS, DEFAULT_MONEY, { today: "", myClubUid: null }).errors).toHaveLength(1);
    expect(suggestFields("wonder", DEFS).map((d) => d.key)).toContain("wonderkids");
    expect(suggestFields("expir", DEFS).map((d) => d.key)).toContain("expiring");
    expect(suggestFields("myt", DEFS).map((d) => d.key)).toContain("myteam");
    const withInternal = [...DEFS, { key: "intl_nation_uid", label: "National team nation id (internal)", group: "Intl", kind: "number" as const }];
    expect(suggestFields("team", withInternal).map((d) => d.key)).not.toContain("intl_nation_uid");
  });
});

describe("international and trait words", () => {
  const defs: FieldDef[] = [
    ...DEFS,
    d("intl_nation", "National team", "text", "International"),
    d("intl_nation_uid", "National team nation id (internal)", "number", "International"),
    d("intl_team_type", "National team type (0 senior)", "number", "International"),
    d("caps", "Caps", "number", "International"),
    d("intl_goals", "International goals", "number", "International"),
    d("youth_caps", "Youth caps", "number", "International"),
    d("youth_goals", "Youth goals", "number", "International"),
    d("traits", "Traits", "text", "Traits"),
  ];
  const parse = (line: string) => parseCommand(line, defs, gbp);
  const traits = (op: "in" | "contains", ...value: string[]) => ({ field: "traits", op, value });

  it("reads caps, goals and youth caps as numbers", () => {
    expect(parse("caps 50- goals 10 ycaps -5 ygoals 1").filters).toEqual([
      { field: "caps", op: "gte", value: 50 },
      { field: "intl_goals", op: "gte", value: 10 },
      { field: "youth_caps", op: "lte", value: 5 },
      { field: "youth_goals", op: "gte", value: 1 },
    ]);
    expect(parse("intl brazil").filters).toEqual([{ field: "intl_nation", op: "contains", value: "brazil" }]);
  });

  it("reads uncapped as no senior caps, and !uncapped as some", () => {
    expect(parse("uncapped ca 140").filters).toEqual([
      { field: "caps", op: "lte", value: 0 },
      { field: "ca", op: "gte", value: 140 },
    ]);
    expect(parse("!uncapped").filters).toEqual([{ field: "caps", op: "gte", value: 1 }]);
  });

  it("finds a trait by its whole name, its start, or a part only it has", () => {
    expect(parse("trait \"dives into tackles\"").filters).toEqual([traits("contains", "dives_into_tackles")]);
    expect(parse("trait:curls").filters).toEqual([traits("contains", "curls_ball")]);
    expect(parse("!trait \"does not dive\"").filters).toEqual([traits("contains", "!does_not_dive_into_tackles")]);
    expect(parse("trait \"cuts inside from right\" age -23").filters).toEqual([
      traits("contains", "cuts_inside_from_right_wing"),
      { field: "age", op: "lte", value: 23 },
    ]);
  });

  it("puts several trait words in one filter, all wanted", () => {
    expect(parse("trait curls trait \"shoots with\" !trait \"dives into\"").filters).toEqual([
      traits("contains", "curls_ball", "shoots_with_power", "!dives_into_tackles"),
    ]);
  });

  it("says which traits a vague word matches, or that none does", () => {
    const vague = parse("trait cuts");
    expect(vague.filters).toEqual([]);
    expect(vague.errors[0]).toMatch(/matches 3 traits \(Cuts Inside From Left Wing, Cuts Inside From Right Wing, Cuts Inside From Both Wings\)/);
    expect(parse("trait flair").errors[0]).toMatch(/no trait called "flair"/);
    expect(parseCommand("trait curls", DEFS, gbp).errors[0]).toMatch(/only players have traits/);
  });

  it("adds typed traits to the traits filter there is", () => {
    const current = [traits("in", "curls_ball", "places_shots"), { field: "ca", op: "gte" as const, value: 140 }];
    expect(mergeFilters(current, [traits("contains", "!places_shots", "tries_tricks")])).toEqual([
      traits("in", "curls_ball", "tries_tricks", "!places_shots"),
      { field: "ca", op: "gte", value: 140 },
    ]);
    expect(mergeFilters([{ field: "ca", op: "gte", value: 140 }], [traits("contains", "curls_ball")])).toEqual([
      { field: "ca", op: "gte", value: 140 },
      traits("contains", "curls_ball"),
    ]);
  });
});

describe("trait columns", () => {
  const defs: FieldDef[] = [...DEFS, d("traits", "Traits", "text", "Traits"), d("trait.curls_ball", "Curls Ball", "bool", "Traits"), d("trait.places_shots", "Places Shots", "bool", "Traits")];

  it("are named with trait: and never by a bare word", () => {
    expect(parseCommand("col trait:curls", defs, gbp).columns).toEqual(["trait.curls_ball"]);
    expect(resolveField("curls", defs)).toEqual({ error: 'no field is called "curls"' });
    expect(suggestFields("places", defs).map((x) => x.key)).not.toContain("trait.places_shots");
  });
});

describe("trait names in the search box", () => {
  it("offers the traits a word after trait starts, best first, and replaces the word with the quoted name", () => {
    const c = traitCompletion("ca 150- trait cu")!;
    expect(c.keys.slice(0, 4)).toEqual(["cuts_inside_from_left_wing", "cuts_inside_from_right_wing", "cuts_inside_from_both_wings", "curls_ball"]);
    expect(c.from).toBe("ca 150- trait ".length);
    expect(withTraitCompleted("ca 150- trait cu", c.from, "curls_ball")).toBe('ca 150- trait "Curls Ball" ');
  });

  it("follows !trait, trait: and an open quote", () => {
    expect(traitCompletion("!trait dive")?.keys).toEqual(["dives_into_tackles", "does_not_dive_into_tackles"]);
    expect(traitCompletion("trait:curl")?.keys).toEqual(["curls_ball"]);
    const q = traitCompletion('trait "cuts inside from l')!;
    expect(q.keys).toEqual(["cuts_inside_from_left_wing"]);
    expect(withTraitCompleted('trait "cuts inside from l', q.from, q.keys[0])).toBe('trait "Cuts Inside From Left Wing" ');
  });

  it("says how many more there are, and stays quiet when no name is being typed", () => {
    const c = traitCompletion("trait s", 3)!;
    expect(c.keys).toHaveLength(3);
    expect(c.total).toBeGreaterThan(3);
    expect(traitCompletion("trait ")).toBeNull();
    expect(traitCompletion("trait curls age")).toBeNull();
    expect(traitCompletion("ca 150-")).toBeNull();
    expect(traitCompletion("portrait cu")).toBeNull();
    expect(traitCompletion('trait "Curls Ball')).toBeNull();
  });

  it("reads a completed name back as the trait", () => {
    expect(parseCommand('trait "Arrives Late In Opponents\' Area"', [d("traits", "Traits", "text", "Traits")], gbp).filters).toEqual([
      { field: "traits", op: "contains", value: ["arrives_late_in_opponents_area"] },
    ]);
  });
});

describe("injury words", () => {
  const defs: FieldDef[] = [...DEFS, d("injury", "Injury", "text", "Condition"), d("injury_return", "Returns from injury", "date", "Condition")];
  const parse = (line: string) => parseCommand(line, defs, gbp);
  const stages = (...value: string[]) => ({ field: "injury", op: "in", value });

  it("reads injured, returning and !injured as the injury stage", () => {
    expect(parse("injured ca 140").filters).toEqual([stages("injured"), { field: "ca", op: "gte", value: 140 }]);
    expect(parse("returning").filters).toEqual([stages("returning")]);
    expect(parse("!injured").filters).toEqual([stages("returning", "fit")]);
    expect(parse("not injured").filters).toEqual([stages("returning", "fit")]);
  });

  it("reads how long he is out in weeks or months, a month being 30 days", () => {
    const withOut = [...defs, d("injury_out", "Out for", "number", "Condition")];
    const out = (op: string, value: number) => ({ field: "injury_out", op, value });
    expect(parseCommand("out -3w", withOut, gbp).filters).toEqual([out("lte", 21)]);
    expect(parseCommand("out 2m-", withOut, gbp).filters).toEqual([out("gte", 60)]);
    expect(parseCommand("out 1m-3m", withOut, gbp).filters).toEqual([out("gte", 30), out("lte", 90)]);
    expect(parseCommand("out 10", withOut, gbp).errors).toEqual(["Out for: enter weeks or months, like 3w or 2m"]);
  });

  it("leaves the words alone where nobody has injuries (staff)", () => {
    expect(parseCommand("injured", DEFS, gbp).filters).toEqual([]);
  });
});

describe("Tab completion", () => {
  const nfs: FieldDef = { key: "not_for_sale", label: "Not for sale", group: "Contract", kind: "bool" };
  const fin: FieldDef = { key: "attr.finishing", label: "Finishing", group: "Attributes", kind: "number" };
  const at = (text: string, d: FieldDef) => text.slice(0, completionStart(text, d));
  it("replaces every word that spells a several-word field, not only the last", () => {
    expect(at("not for sale", nfs)).toBe("");
    expect(at("not for sa", nfs)).toBe("");
    expect(at("pa 150- not for sa", nfs)).toBe("pa 150- ");
    expect(at("for sale", nfs)).toBe("");
    expect(at("Not  For sale", nfs)).toBe("");
  });
  it("offers only the fields the earlier words spell, when some do", () => {
    const defs = [nfs, fin, { key: "season_apps", label: "Apps this season", group: "Season", kind: "number" as const }];
    expect(suggestForLine("not for sa", "sa", defs).map((d) => d.key)).toEqual(["not_for_sale"]);
    expect(suggestForLine("pa 150- sa", "sa", defs).map((d) => d.key).sort()).toEqual(["not_for_sale", "season_apps"]);
  });
  it("keeps words that are not part of the field's name", () => {
    expect(at("pa 150- sale", nfs)).toBe("pa 150- ");
    expect(at("sale not for sa", nfs)).toBe("sale ");
    expect(at("age 20 fin", fin)).toBe("age 20 ");
    expect(at("fin", fin)).toBe("");
  });
});
