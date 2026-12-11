// The command bar: several filters typed on one line, e.g.
//
//   pa 150- age -21 fin 15 otb 15 pace>=15 club arsenal pos st,aml contract
//
// A term is a field and a value. Fields can be shortened to any unambiguous start ("fin"), the first
// letters of their words ("otb" = off the ball), or a few common names ("pos"). For numbers:
// "15" or "15-" means at least 15, "-21" at most 21, "16-21" between; operators work too (>=, <=, >,
// <, =, !=). Text matches part of the name ("club arsenal"); use quotes for several words
// ("club \"real madrid\""). Dates: "expires 2031-06-30" means on or before; ".." gives a range.
// Yes/no fields stand alone ("contract") or take a yes or no; "!contract" means not. Gender is not a term:
// it is the global setting in the top bar. Listing: "listed" (for transfer or loan), "listed none",
// "listed transfer,loan", or just "loan" / "transfer" / "!loan". Columns: "col fin,dri,pac" shows those fields as
// columns (alone, or among filters: "pa 150- col fin,dri"). Shortlists: "short" (on any list), "!short", or
// "short:january" (on the list called that; a unique start of the name will do). International: "caps 50-",
// "goals 10-", "ycaps 10-", "uncapped" (no senior caps; "!uncapped" has some). Traits: "trait curls" (has the one trait
// whose name starts with or contains that; "col trait:curls" shows its yes/no column; quotes for several words: trait "cuts inside from left"), "!trait dives" (has
// not); several go into the one traits filter, all of them wanted. Injuries: "injured" (before he returns from injury),
// "returning" (training again, not yet fully fit), "!injured" (fit or returning: available); "out -2w", "out 3m-", "out 10d-30d" (time until he returns from injury:
// d, w, m; a month is 30 days). Pure; unit-tested.

import type { FieldDef, Filter, Op } from "../bindings";
import { parseValue } from "./filters";
import { HEIGHT_FIELD } from "./height";
import { findTraits, mergeTraits, NO_TRAITS, searchTraits, TRAIT_COLUMN_PREFIX, traitLabel, TRAITS_FIELD, traitsFilter, withTrait } from "./traits";
import { isListingWord, LISTING_FIELD, standaloneListing, wordsToValues } from "./listing";
import { INJURY_FIELD, injuryWord } from "./injury";
import type { MoneySetting } from "./money";
import { QUICK_FILTERS, type QuickContext } from "./quick";
import { resolveListName, SHORTLISTED } from "./shortlist";

/** Short words for fields; a list is tried in order (the first the field list has wins). */
const ALIASES: Record<string, string | string[]> = {
  pos: "best_position",
  position: "best_position",
  listed: "listing",
  availability: "listing",
  contract: "has_contract",
  loaned: "on_loan",
  onloan: "on_loan",
  parent: "loan_from",
  // a person's current reputation; a club's reputation (else "rep" is reputation or reputation level)
  rep: ["current_reputation", "reputation"],
  height: "height",
  foot: "right_foot",
  short: SHORTLISTED,
  out: "injury_out",
  shortlist: SHORTLISTED,
  shortlists: SHORTLISTED,
  growth: "forecast_growth",
  pagap: "pa_gap",
  headroom: "pa_gap",
  intl: "intl_nation",
  goals: "intl_goals",
  ycaps: "youth_caps",
  ygoals: "youth_goals",
};

/** Lower case, letters and digits only. */
const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, "");

/** "attr.off_the_ball" -> "off_the_ball"; "pos.ST" -> "ST". */
const bareKey = (key: string) => key.replace(/^(attr|pos|personality)\./, "");

/** A field's two spellings, its key and its label, each as lower-case words. */
function nameWords(def: FieldDef): string[][] {
  return [bareKey(def.key).replace(/_/g, " "), def.label.replace(/\(.*?\)/g, " ")].map((t) =>
    t.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean),
  );
}

/** The words a field is known by: its key, its label, and the initials of each. */
function names(def: FieldDef): { full: string[]; initials: string[] } {
  const words = nameWords(def);
  return {
    full: words.map((w) => w.join("")),
    initials: words.filter((w) => w.length > 1).map((w) => w.map((x) => x[0]).join("")),
  };
}

export type Resolved = { def: FieldDef } | { error: string };

/** A trait word against the game's traits: the one key it names, or an error that names a few when it is not one. */
export function resolveTrait(word: string): { key: string } | { error: string } {
  if (norm(word) === "") return { error: "Trait: name a trait, for example trait curls" };
  const hits = findTraits(word);
  if (hits.length === 1) return { key: hits[0] };
  if (hits.length === 0) return { error: `Trait: no trait called "${word}"` };
  const some = hits.slice(0, 3).map(traitLabel).join(", ");
  return { error: `Trait: "${word}" matches ${hits.length} traits (${some}${hits.length > 3 ? ", …" : ""}); say more` };
}

/** Common FM role acronyms for `role <name> <score>` and `col role:<name>`. */
const ROLE_ALIASES: Record<string, string> = {
  gk: "Goalkeeper",
  bpgk: "Ball-Playing Goalkeeper",
  nngk: "No-Nonsense Goalkeeper",
  cb: "Centre-Back",
  bpcb: "Ball-Playing Centre-Back",
  nncb: "No-Nonsense Centre-Back",
  wcb: "Wide Centre-Back",
  acb: "Advanced Centre-Back",
  ocb: "Overlapping Centre-Back",
  fb: "Full-Back",
  ifb: "Inside Full-Back",
  wb: "Wing-Back",
  iwb: "Inside Wing-Back",
  awb: "Advanced Wing-Back",
  pwb: "Playmaking Wing-Back",
  dm: "Defensive Midfielder",
  dlp: "Deep-Lying Playmaker",
  hb: "Half-Back",
  bbm: "Box-to-Box Midfielder",
  bbp: "Box-to-Box Playmaker",
  cm: "Central Midfielder",
  ap: "Advanced Playmaker",
  am: "Attacking Midfielder",
  fr: "Free Role",
  wm: "Wide Midfielder",
  if: "Inside Forward",
  iw: "Inside Winger",
  pw: "Playmaking Winger",
  wf: "Wide Forward",
  cf: "Centre Forward",
  dlf: "Deep-Lying Forward",
  f9: "False Nine",
  tf: "Target Forward",
  ss: "Second Striker",
};

const isRoleKey = (key: string) => key.startsWith("role.") || key.startsWith("role_pa.");

/** Resolves a role word ("ap", "poacher", "inside forward") against the catalogue's `role.*` fields. */
export function resolveRoleField(word: string, defs: FieldDef[], atPa = false): Resolved {
  const roleDefs = defs.filter((d) => d.key.startsWith("role."));
  const w = norm(word);
  if (w === "") return { error: "Role: name a role, for example role ap 17" };
  const wrap = (d: FieldDef): Resolved =>
    atPa ? { def: { ...d, key: `role_pa.${d.key.slice(5)}`, label: `${d.label} (PA)` } } : { def: d };
  const alias = ROLE_ALIASES[w];
  if (alias) {
    const hit = roleDefs.find((d) => d.label.toLowerCase() === alias.toLowerCase());
    if (hit) return wrap(hit);
  }
  const exact = roleDefs.filter((d) => {
    const n = names(d);
    return n.full.includes(w) || n.initials.includes(w);
  });
  if (exact.length === 1) return wrap(exact[0]);
  const starts = roleDefs.filter((d) => names(d).full.some((n) => n.startsWith(w)));
  if (starts.length === 1) return wrap(starts[0]);
  if (exact.length > 1 || starts.length > 1) {
    const list = (exact.length > 1 ? exact : starts).slice(0, 6).map((d) => d.label).join(", ");
    return { error: `Role: "${word}" could mean ${list}${starts.length > 6 ? ", …" : ""}` };
  }
  return { error: `Role: no role is called "${word}"` };
}

/** The field a typed word means. Exact names win over shortened ones; an ambiguous start is an error. */
export function resolveField(word: string, defs: FieldDef[]): Resolved {
  const rolePrefix = /^(role_?pa|role):(.*)$/i.exec(word);
  if (rolePrefix) return resolveRoleField(rolePrefix[2], defs, rolePrefix[1].toLowerCase() !== "role");
  const traitPrefix = /^traits?:(.+)$/i.exec(word);
  if (traitPrefix) {
    const r = resolveTrait(traitPrefix[1]);
    if ("error" in r) return r;
    const d = defs.find((x) => x.key === TRAIT_COLUMN_PREFIX + r.key);
    return d ? { def: d } : { error: "Trait: only players have traits" };
  }
  const baseDefs = defs.filter((d) => !isRoleKey(d.key) && !d.key.startsWith(TRAIT_COLUMN_PREFIX));
  const w = norm(word);
  if (w === "") return { error: "a field name is missing" };
  for (const alias of [ALIASES[w] ?? []].flat()) {
    const d = baseDefs.find((x) => x.key === alias);
    if (d) return { def: d };
  }
  const exact = baseDefs.filter((d) => names(d).full.includes(w) || names(d).initials.includes(w));
  if (exact.length === 1) return { def: exact[0] };
  if (exact.length > 1) {
    // a bare key equal to the word beats a label or initials ("st" is the ST position, not "stamina")
    const byKey = exact.filter((d) => norm(bareKey(d.key)) === w);
    if (byKey.length === 1) return { def: byKey[0] };
  }
  const starts = baseDefs.filter((d) => names(d).full.some((n) => n.startsWith(w)));
  if (starts.length === 1) return { def: starts[0] };
  if (exact.length > 1 || starts.length > 1) {
    const list = (exact.length > 1 ? exact : starts).slice(0, 6).map((d) => bareKey(d.key)).join(", ");
    return { error: `"${word}" could mean ${list}${starts.length > 6 ? ", …" : ""}` };
  }
  return { error: `no field is called "${word}"` };
}

const QUICK_SUGGESTIONS: { def: FieldDef; requires: string[] }[] = [
  { def: { key: "wonderkids", label: "Wonderkids", group: "Quick", kind: "bool" }, requires: ["age", "pa", "best_position"] },
  { def: { key: "highgrowth", label: "High growth", group: "Quick", kind: "bool" }, requires: ["forecast_growth"] },
  { def: { key: "free", label: "Free agents", group: "Quick", kind: "bool" }, requires: ["has_contract"] },
  { def: { key: "expiring", label: "Contract ending", group: "Quick", kind: "bool" }, requires: ["expires"] },
  { def: { key: "myteam", label: "My team", group: "Quick", kind: "bool" }, requires: ["club"] },
];

/** Fields (and quick-filter shorthands) whose names start with what is typed, for the suggestions under the bar. */
export function suggestFields(word: string, defs: FieldDef[], limit = 8): FieldDef[] {
  const w = norm(word);
  if (w === "") return [];
  const quickDefs = QUICK_SUGGESTIONS.filter((q) => q.requires.every((k) => defs.some((d) => d.key === k))).map((q) => q.def);
  const baseDefs = [...quickDefs, ...defs.filter((d) => !isRoleKey(d.key) && !d.key.startsWith(TRAIT_COLUMN_PREFIX) && !/\(internal\)/i.test(d.label))];
  const score = (d: FieldDef) => {
    const n = names(d);
    if (n.full.includes(w) || n.initials.includes(w)) return 0;
    if (n.full.some((x) => x.startsWith(w))) return 1;
    if (n.full.some((x) => x.includes(w))) return 2;
    return 9;
  };
  return baseDefs
    .map((d) => [d, score(d)] as const)
    .filter(([, s]) => s < 9)
    .sort((a, b) => a[1] - b[1])
    .slice(0, limit)
    .map(([d]) => d);
}

/** Where Tab's completion to field `def` starts in `text`: at the word being typed, or earlier when the words before it
 * spell part of a several-word name with it ("not for sa" -> all three words become `not_for_sale`). */
export function completionStart(text: string, def: FieldDef): number {
  const typed = [...text.matchAll(/\S+/g)];
  if (typed.length === 0) return text.length;
  const last = typed.length - 1;
  const word = (i: number) => norm(typed[i][0]);
  let from = last;
  for (const name of nameWords(def)) {
    // the longest run of whole words of the name ending in the word being typed (a start of the next one)
    for (let k = Math.min(typed.length, name.length); k > last - from + 1; k--) {
      const fits = (i: number) =>
        name.slice(i, i + k - 1).every((w, j) => word(last - k + 1 + j) === w) && name[i + k - 1].startsWith(word(last));
      if (Array.from({ length: name.length - k + 1 }, (_, i) => i).some(fits)) {
        from = last - k + 1;
        break;
      }
    }
  }
  return typed[from].index ?? text.length;
}

/** The fields Tab offers for the word being typed at the end of `text`: as `suggestFields`, but when the words before it
 * spell part of some fields' names with it ("not for sa"), only those. */
export function suggestForLine(text: string, word: string, defs: FieldDef[], limit = 8): FieldDef[] {
  const all = suggestFields(word, defs, Number.MAX_SAFE_INTEGER);
  const lastAt = text.length - word.length;
  const phrase = all.filter((d) => completionStart(text, d) < lastAt);
  return (phrase.length > 0 ? phrase : all).slice(0, limit);
}

/** Splits a line into words; quoted text (with its spaces) stays part of its word, quotes removed.
 * Foot/inch marks immediately after a digit (e.g. `6'2`, `6'2"`) are kept intact. */
export function tokenize(line: string): string[] {
  const out: string[] = [];
  let cur = "";
  let i = 0;
  while (i < line.length) {
    const ch = line[i];
    if (/\s/.test(ch)) {
      if (cur !== "") {
        out.push(cur);
        cur = "";
      }
      i++;
      continue;
    }
    const afterDigit = cur.length > 0 && /\d/.test(cur[cur.length - 1]);
    if ((ch === '"' || ch === "'") && !afterDigit) {
      const quote = ch;
      i++;
      while (i < line.length && line[i] !== quote) {
        cur += line[i++];
      }
      if (i < line.length && line[i] === quote) i++;
      continue;
    }
    cur += ch;
    i++;
  }
  if (cur !== "") out.push(cur);
  return out;
}

const OPERATOR = /^(.*?)(>=|<=|!=|=|:|>|<)(.*)$/;

export interface Parsed {
  filters: Filter[];
  /** Keys of the fields a `col` term asks to show as columns, in the order typed, each once. */
  columns: string[];
  errors: string[];
}

/** "trait", "!trait" or "traits" and the start of a trait's name, at the end of the line ("trait cu", "trait \"cuts in"). */
const TRAIT_TYPING = /(^|\s)!?traits?(:|\s+)("?)([^"]*)$/i;

/**
 * The traits the end of a line may be naming, for the search box to offer: `from` is where the name (with its opening
 * quote, if any) starts, so a pick replaces it. Names that start with what is typed come first, then those with a word
 * that does, then those that contain it. Null when the line does not end in a trait name being typed (an unquoted
 * name ends at a space).
 */
export function traitCompletion(text: string, limit = 6): { from: number; keys: string[]; total: number } | null {
  const m = TRAIT_TYPING.exec(text);
  if (!m) return null;
  const [, , , quote, partial] = m;
  if (quote === "" && /\s/.test(partial)) return null;
  const w = partial.trim().toLowerCase();
  if (w === "") return null;
  const rank = (k: string) => {
    const name = traitLabel(k).toLowerCase();
    if (name.startsWith(w)) return 0;
    return name.split(/\s+/).some((x) => x.startsWith(w)) ? 1 : 2;
  };
  const hits = searchTraits(w)
    .map((k, i) => ({ k, i, r: rank(k) }))
    .sort((a, b) => a.r - b.r || a.i - b.i)
    .map((x) => x.k);
  if (hits.length === 1 && traitLabel(hits[0]).toLowerCase() === w) return null;
  return { from: text.length - partial.length - quote.length, keys: hits.slice(0, limit), total: hits.length };
}

/** The line with the trait name being typed replaced by a trait's whole name, quoted, and a space after it. */
export function withTraitCompleted(text: string, from: number, key: string): string {
  return `${text.slice(0, from)}"${traitLabel(key)}" `;
}

/** "col", "cols", "column", "columns", optionally glued to its list with ":" or "=" ("col:fin,dri"). */
const COLUMN_TERM = /^(?:cols?|columns?)(?:[:=](.*))?$/i;
/** "trait" or "traits", optionally glued to the trait's words with ":" or "=" ("trait:cuts"). */
const TRAIT_TERM = /^traits?(?:[:=](.*))?$/i;
/** "role", "rolepa", "role_pa", optionally glued to the role name with ":" or "=" ("role:ap 17"). */
const ROLE_TERM = /^(role_?pa|role)(?:[:=](.*))?$/i;

const QUICK_ALIASES: Record<string, string> = {
  wonderkid: "young",
  wonderkids: "young",
  highgrowth: "high-growth",
  free: "free",
  freeagent: "free",
  freeagents: "free",
  expiring: "contract-ending",
  myteam: "mine",
};

const QUICK_REQUIRES: Record<string, string[]> = {
  young: ["age", "pa", "best_position"],
  "high-growth": ["forecast_growth"],
  free: ["has_contract"],
  "contract-ending": ["expires"],
  mine: ["club"],
  "exclude-my-team": ["club"],
};

/** Every term of a line as filters (and columns to show), and what could not be understood. */
export function parseCommand(line: string, defs: FieldDef[], money: MoneySetting, quick?: QuickContext): Parsed {
  const tokens = tokenize(line);
  const filters: Filter[] = [];
  const columns: string[] = [];
  const errors: string[] = [];
  let i = 0;

  /** "fin,dri,pac": each word is a field, found the way a filter's field is; Name is always a column. */
  const columnList = (list: string) => {
    const parts = list.split(",").map((t) => t.trim()).filter(Boolean);
    if (parts.length === 0) errors.push("Columns: name the fields, for example col fin,dri,pac");
    for (const part of parts) {
      const r = resolveField(part, defs);
      if ("error" in r) errors.push(`Columns: ${r.error}`);
      else if (r.def.key !== "name" && !columns.includes(r.def.key)) columns.push(r.def.key);
    }
  };

  const push = (def: FieldDef, op: Op, text: string, shift = 0) => {
    const r = parseValue(def, text, money);
    if ("err" in r) errors.push(`${fieldName(def)}: ${r.err}`);
    else if (shift !== 0 && typeof r.v !== "number") errors.push(`${fieldName(def)}: > and < need a number`);
    else filters.push({ field: def.key, op, value: typeof r.v === "number" ? r.v + shift : r.v });
  };
  /** Text: a list is "is one of" for a nation or position, else "contains any"; a position or nation code must match exactly, the rest is "contains". */
  const textTerm = (def: FieldDef, text: string, exact: boolean) => {
    const upper = def.key === "best_position" || def.key === "nation_code";
    const fix = (p: string) => (upper ? p.toUpperCase() : p);
    const parts = text.split(",").map((t) => t.trim()).filter(Boolean);
    if (parts.length === 0) errors.push(`${fieldName(def)}: a value is missing`);
    // several values: a nation or a position must match one of them exactly; other text may contain any of them
    else if (parts.length > 1) filters.push({ field: def.key, op: upper || def.key === "nation" ? "in" : "contains", value: parts.map(fix) });
    else filters.push({ field: def.key, op: exact || upper ? "eq" : "contains", value: fix(parts[0]) });
  };

  while (i < tokens.length) {
    let tok = tokens[i++];
    let negate = false;
    if (tok.toLowerCase() === "not" && i < tokens.length) {
      negate = true;
      tok = tokens[i++];
    } else if (tok.startsWith("!") && tok.length > 1) {
      negate = true;
      tok = tok.slice(1);
    }

    // "col fin,dri,pac": show those fields as columns (a list that ends in a comma carries on in the next word)
    const columnTerm = negate ? null : COLUMN_TERM.exec(tok);
    if (columnTerm) {
      let list = columnTerm[1] ?? "";
      if (list === "" && i < tokens.length) list = tokens[i++];
      while (list.endsWith(",") && i < tokens.length) list += tokens[i++];
      columnList(list);
      continue;
    }

    // "role ap 17", "role poacher 16-18", "rolepa if 18": filter by role score (current or at PA)
    const roleTerm = negate ? null : ROLE_TERM.exec(tok);
    if (roleTerm) {
      const atPa = roleTerm[1].toLowerCase() !== "role";
      let roleWord = roleTerm[2] ?? "";
      if (roleWord === "" && i < tokens.length) roleWord = tokens[i++];
      const rr = resolveRoleField(roleWord, defs, atPa);
      if ("error" in rr) {
        errors.push(rr.error);
        if (i < tokens.length && /^(?:>=|<=|!=|=|>|<)?-?\d/.test(tokens[i])) i++;
        continue;
      }
      const def = rr.def;
      if (i >= tokens.length) {
        errors.push(`${fieldName(def)}: a value is missing`);
        continue;
      }
      let valTok = tokens[i++];
      let rOp: string | null = null;
      const opMatch = /^(>=|<=|!=|=|>|<)(.*)$/.exec(valTok);
      if (opMatch) {
        rOp = opMatch[1];
        valTok = opMatch[2] || (i < tokens.length ? tokens[i++] : "");
      }
      if (valTok === "") {
        errors.push(`${fieldName(def)}: a value is missing`);
      } else if (rOp !== null) {
        if (rOp === ">=") push(def, "gte", valTok);
        else if (rOp === "<=") push(def, "lte", valTok);
        else if (rOp === ">") push(def, "gte", valTok, 0.1);
        else if (rOp === "<") push(def, "lte", valTok, -0.1);
        else if (rOp === "!=") push(def, "ne", valTok);
        else push(def, "eq", valTok);
      } else {
        const range = /^(.*?)(\.\.|-)(.*)$/.exec(valTok);
        if (valTok.startsWith("-") && !valTok.slice(1).includes("-")) push(def, "lte", valTok.slice(1));
        else if (!range) push(def, "gte", valTok);
        else {
          const [, lo, , hi] = range;
          if (lo === "" && hi === "") errors.push(`${fieldName(def)}: a value is missing`);
          if (lo !== "") push(def, "gte", lo);
          if (hi !== "") push(def, "lte", hi);
        }
      }
      continue;
    }

    // "trait cuts", "!trait dives": has (or has not) that trait
    const traitTerm = TRAIT_TERM.exec(tok);
    if (traitTerm) {
      let word = traitTerm[1] ?? "";
      if (word === "" && i < tokens.length) word = tokens[i++];
      const r = resolveTrait(word);
      if ("error" in r) errors.push(r.error);
      else if (defs.some((d) => d.key === TRAITS_FIELD)) {
        // several trait words make one filter
        const at = filters.findIndex((f) => f.field === TRAITS_FIELD);
        const merged = mergeTraits(at >= 0 ? filters[at] : undefined, traitsFilter(withTrait(NO_TRAITS, r.key, negate))!);
        if (at >= 0) filters.splice(at, 1);
        if (merged) filters.push(merged);
      } else errors.push("Trait: only players have traits");
      continue;
    }

    // "injured", "returning", "!injured": the injury stage at the in-game date
    const stages = injuryWord(norm(tok), negate);
    if (stages && defs.some((d) => d.key === INJURY_FIELD)) {
      filters.push({ field: INJURY_FIELD, op: "in", value: stages });
      continue;
    }

    // "uncapped": no senior caps ("!uncapped": at least one)
    if (norm(tok) === "uncapped" && defs.some((d) => d.key === "caps")) {
      filters.push(negate ? { field: "caps", op: "gte", value: 1 } : { field: "caps", op: "lte", value: 0 });
      continue;
    }

    // "loan" and "transfer" stand alone: listed for that ("!loan": not listed for loan)
    const standalone = standaloneListing(norm(tok), negate);
    if (standalone) {
      filters.push({ field: LISTING_FIELD, op: "in", value: standalone });
      continue;
    }

    // quick-filter shorthands: "wonderkids", "free", "expiring", "myteam", "!myteam", "!free"
    const qBase = QUICK_ALIASES[norm(tok)];
    if (qBase) {
      const qId = qBase === "mine" && negate ? "exclude-my-team" : qBase;
      const req = QUICK_REQUIRES[qId] ?? [];
      if (req.every((k) => defs.some((d) => d.key === k))) {
        if (negate && qBase === "free") {
          filters.push({ field: "has_contract", op: "eq", value: true });
          continue;
        }
        if (negate && qBase !== "mine") {
          errors.push(`"!" and "not" do not work with ${tok}`);
          continue;
        }
        const qf = QUICK_FILTERS.find((q) => q.id === qId);
        if (qf) {
          const added = qf.filters(quick ?? { today: "", myClubUid: null });
          if (added) filters.push(...added);
          else errors.push(`${qf.label}: ${qf.unavailable ?? "not available"}`);
          continue;
        }
      }
    }

    // the operator, if any: "pa>=160", "club:arsenal", "pa >= 160", "pa >=160"
    let fieldWord = tok;
    let op: string | null = null;
    let rest = "";
    const glued = OPERATOR.exec(tok);
    if (glued && glued[1] !== "") {
      [, fieldWord, op, rest] = glued;
    } else if (i < tokens.length && /^(>=|<=|!=|=|:|>|<)/.test(tokens[i])) {
      const next = /^(>=|<=|!=|=|:|>|<)(.*)$/.exec(tokens[i++])!;
      op = next[1];
      rest = next[2];
    }

    const r = resolveField(fieldWord, defs);
    if ("error" in r) {
      errors.push(r.error);
      // skip the value that most likely belonged to the unknown field
      if (op === null && i < tokens.length && "error" in resolveField(tokens[i], defs)) i++;
      continue;
    }
    const def = r.def;

    if (def.key === LISTING_FIELD) {
      // "listed" alone is listed for either; "!listed" / "not listed" is not listed; or name what for
      let words: string[];
      if (op !== null) words = (rest !== "" ? rest : i < tokens.length ? tokens[i++] : "").split(",");
      else if (negate) words = ["none"];
      else if (i < tokens.length && isListingWord(tokens[i])) words = tokens[i++].split(",");
      else words = ["either"];
      const r = wordsToValues(words);
      if ("unknown" in r) errors.push(`Listed for: use transfer, loan, both or none (not "${r.unknown.join(", ")}")`);
      else filters.push({ field: LISTING_FIELD, op: op === "!=" ? "in" : "in", value: op === "!=" ? ["none", "transfer", "loan", "both"].filter((v) => !r.values.includes(v)) : r.values });
      continue;
    }

    if (def.kind === "bool") {
      let yes = true;
      const answer = op !== null ? (rest !== "" ? rest : i < tokens.length ? tokens[i++] : "") : null;
      if (answer !== null) {
        const t = answer.toLowerCase();
        if (["yes", "true", "y", "1"].includes(t)) yes = true;
        else if (["no", "false", "n", "0"].includes(t)) yes = false;
        else if (def.key === SHORTLISTED) {
          // "short:january": on that list ("!short:january", "short != january": not on it)
          const list = resolveListName(answer, defs);
          if ("error" in list) errors.push(`Shortlist: ${list.error}`);
          else filters.push({ field: list.def.key, op: "eq", value: !(negate || op === "!=") });
          continue;
        } else {
          errors.push(`${fieldName(def)}: use yes or no`);
          continue;
        }
        if (op === "!=") yes = !yes;
      } else if (i < tokens.length && ["yes", "no", "true", "false"].includes(tokens[i].toLowerCase())) {
        yes = ["yes", "true"].includes(tokens[i++].toLowerCase());
      }
      filters.push({ field: def.key, op: "eq", value: negate ? !yes : yes });
      continue;
    }
    if (negate) {
      errors.push(`"!" and "not" only work with yes/no fields such as contract`);
      continue;
    }

    let text = rest;
    if (text === "") {
      if (i >= tokens.length) {
        errors.push(`${fieldName(def)}: a value is missing`);
        continue;
      }
      text = tokens[i++];
    }
    // allow "height 6' 2\"" (space between feet and inches)
    if (def.key === HEIGHT_FIELD && /^\d(?:'|ft\.?)$/i.test(text) && i < tokens.length && /^\d{1,2}(?:"|in\.?)?$/i.test(tokens[i])) {
      text = `${text} ${tokens[i++]}`;
    }

    if (op !== null) {
      if (op === ">=") push(def, "gte", text);
      else if (op === "<=") push(def, "lte", text);
      else if (op === ">") push(def, "gte", text, 1);
      else if (op === "<") push(def, "lte", text, -1);
      else if (op === "!=") push(def, "ne", text);
      else if (def.kind === "text") textTerm(def, text, op === "=");
      else push(def, "eq", text);
      continue;
    }

    // no operator: the shape of the value decides
    if (def.kind === "text") {
      textTerm(def, text, false);
    } else if (def.kind === "date") {
      const at = text.indexOf("..");
      if (at < 0) push(def, "lte", text);
      else {
        const loText = text.slice(0, at);
        const hiText = text.slice(at + 2);
        if (loText === "" && hiText === "") {
          errors.push(`${fieldName(def)}: a value is missing`);
        } else if (loText !== "" && hiText !== "") {
          const lo = parseValue(def, loText, money);
          const hi = parseValue(def, hiText, money);
          if ("err" in lo) errors.push(`${fieldName(def)}: ${lo.err}`);
          if ("err" in hi) errors.push(`${fieldName(def)}: ${hi.err}`);
          if (!("err" in lo) && !("err" in hi)) {
            if (typeof lo.v === "string" && typeof hi.v === "string" && lo.v > hi.v) {
              errors.push(`${fieldName(def)}: the start date is after the end date`);
            } else {
              filters.push({ field: def.key, op: "gte", value: lo.v });
              filters.push({ field: def.key, op: "lte", value: hi.v });
            }
          }
        } else {
          if (loText !== "") push(def, "gte", loText);
          if (hiText !== "") push(def, "lte", hiText);
        }
      }
    } else {
      // numbers: "15" and "15-" at least, "-21" at most, "16-21" or "16..21" between
      const range = /^(.*?)(\.\.|-)(.*)$/.exec(text.startsWith("-") ? `${text}` : text);
      if (text.startsWith("-") && !text.slice(1).includes("-")) push(def, "lte", text.slice(1));
      else if (!range) push(def, "gte", text);
      else {
        const [, lo, , hi] = range;
        if (lo === "" && hi === "") errors.push(`${fieldName(def)}: a value is missing`);
        if (lo !== "") push(def, "gte", lo);
        if (hi !== "") push(def, "lte", hi);
      }
    }
  }
  return { filters, columns, errors };
}

/** Adds filters to a list: a new filter replaces one on the same field and condition. */
export function mergeFilters(current: Filter[], added: Filter[]): Filter[] {
  let out = [...current];
  for (const a of added) {
    // a traits filter adds its picks to the one there is
    if (a.field === TRAITS_FIELD) {
      const at = out.findIndex((f) => f.field === TRAITS_FIELD);
      const merged = mergeTraits(at >= 0 ? out[at] : undefined, a);
      if (at >= 0) out.splice(at, 1, ...(merged ? [merged] : []));
      else if (merged) out.push(merged);
      continue;
    }
    const exclusive = (f: Filter) =>
      f.field === a.field &&
      (f.op === a.op ||
        // a text match or a list replaces the other kinds of text match
        (["eq", "contains", "in"].includes(f.op) && ["eq", "contains", "in"].includes(a.op) && typeof a.value !== "number"));
    const at = out.findIndex(exclusive);
    out = out.filter((f) => !exclusive(f));
    if (at >= 0) out.splice(Math.min(at, out.length), 0, a);
    else out.push(a);
  }
  return out;
}

const fieldName = (def: FieldDef) => {
  const t = def.label.replace(/\s*\(.*\)\s*$/, "");
  return t.charAt(0).toUpperCase() + t.slice(1);
};
