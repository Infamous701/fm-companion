#!/usr/bin/env node
// Writes docs/fields.md: every game field FM Companion reads, built from layouts/*.json (our own
// findings, checked against the game) and the SQLite schema. It lists only fields with an offset in
// a layout; it never copies anything from third-party tables.
//
//   node scripts/fields-doc.mjs           rewrite docs/fields.md
//   node scripts/fields-doc.mjs --check   fail if docs/fields.md is out of date (CI)

import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "docs", "fields.md");

// ---- layouts, resolved the way fm-layout does (crates/fm-layout/src/merge.rs) ----

const raw = Object.fromEntries(
  readdirSync(join(root, "layouts"))
    .filter((f) => f.endsWith(".json"))
    .map((f) => {
      const l = JSON.parse(readFileSync(join(root, "layouts", f), "utf8"));
      return [l.id, l];
    }),
);

function deepMerge(base, over) {
  for (const [k, v] of Object.entries(over)) {
    const b = base[k];
    if (isObj(b) && isObj(v)) deepMerge(b, v);
    else base[k] = structuredClone(v);
  }
  return base;
}
const isObj = (v) => v !== null && typeof v === "object" && !Array.isArray(v);

function resolve(id) {
  const own = structuredClone(raw[id]);
  const parent = own.extends;
  delete own.extends;
  return parent ? deepMerge(resolve(parent), own) : own;
}

// Newest layout per game; "FM27" is the development target.
const byGame = {};
for (const l of Object.values(raw)) {
  const cur = byGame[l.game];
  if (!cur || versionKey(l.module_version) > versionKey(cur.module_version)) byGame[l.game] = l;
}
function versionKey(v) {
  return v.split(".").map((n) => n.padStart(4, "0")).join(".");
}
const main = resolve(byGame.FM27.id);
const fm26 = byGame.FM26 ? resolve(byGame.FM26.id) : null;

// Sections that are not game fields: RTTI names, compiler conventions, save-file format constants.
const SKIP = new Set(["schema", "id", "game", "module", "module_version", "source", "abi", "class_names", "class_offsets", "save_file"]);

// ---- schema: table -> columns, from db/schema.sql and db/migrations ----

const columns = {};
const sqlFiles = [join(root, "db", "schema.sql"), ...readdirSync(join(root, "db", "migrations")).sort().map((f) => join(root, "db", "migrations", f))];
for (const file of sqlFiles) {
  const sql = readFileSync(file, "utf8").replace(/--[^\n]*/g, "");
  // Statements in file order: a rebuilt table is created as x_new, the old one dropped, x_new renamed.
  const stmt =
    /CREATE TABLE (?:IF NOT EXISTS )?(\w+)\s*\(([\s\S]*?)\)\s*(?:WITHOUT ROWID\s*)?;|ALTER TABLE (\w+) ADD COLUMN (\w+)|ALTER TABLE (\w+) RENAME TO (\w+)|DROP TABLE (?:IF EXISTS )?(\w+)/gi;
  for (const m of sql.matchAll(stmt)) {
    if (m[1]) {
      const cols = (columns[m[1]] = new Set());
      for (const line of m[2].split(",")) {
        const name = line.trim().match(/^(\w+)\s+(?:INTEGER|TEXT|REAL|BLOB|NUMERIC)/i);
        if (name) cols.add(name[1]);
      }
    } else if (m[3]) (columns[m[3]] ??= new Set()).add(m[4]);
    else if (m[5]) {
      columns[m[6]] = columns[m[5]] ?? new Set();
      delete columns[m[5]];
    } else if (m[7]) delete columns[m[7]];
  }
}

// Which table a layout section's values end up in. Matching is by exact column name only.
const TABLES = {
  person: ["person"],
  player: ["player"],
  staff: ["staff"],
  club: ["club"],
  club_info: ["club"],
  club_finance: ["club"],
  club_budget: ["club"],
  contract: ["contract"],
  nation: ["nation"],
  competition: ["competition"],
  team: ["team"],
  injury: ["player_injury"],
  injury_type: ["player_injury"],
  season_stats_record: ["player_season_stats"],
  comp_stats_record: ["player_season_stats"],
  save: ["save"],
  clock: ["scan"],
};
// Fields stored under another name, or in their own table (one row per key, bit or position).
const ALIASES = {
  "clock.current_date": "scan.game_date",
  "save.name": "save.save_name",
  "injury_type.name": "player_injury.name",
  "person.nation": "person.nation_uid",
  "person.personality": "person.adaptability … controversy",
  "person.traits": "player_trait",
  "player.attributes": "player_attribute",
  "player.positions": "player_position",
  "player.guide_value": "player.value",
  "player.transfer_value": "player.value",
  "staff.attributes": "staff_attribute",
  "staff.attributes_plain": "staff_attribute",
  "club.nation": "club.nation_uid",
  "club.league_nation": "club.league_nation_uid",
  "contract.team": "contract.team_id",
  "team.type": "team.team_type",
  "team.club": "team.club_uid",
  "team.competition": "team.competition_uid",
  "team.captain": "team.captain_uid",
  "team.vice_captain": "team.vice_captain_uid",
  "tactic_memory.name": "squad_tactic.name",
  "tactic_memory.mentality": "squad_tactic.mentality",
  "tactic_memory.instructions": "squad_tactic.instructions",
};

function storedAs(section, name) {
  const alias = ALIASES[`${section}.${name}`];
  if (alias) {
    // Keep the aliases honest as the schema changes.
    const [t, c] = alias.split(/[.\s]/);
    if (!columns[t] || (c && !columns[t].has(c))) throw new Error(`fields-doc: alias ${section}.${name} -> ${alias} is not in the schema`);
    return alias;
  }
  for (const t of TABLES[section] ?? []) if (columns[t]?.has(name)) return `${t}.${name}`;
  return "";
}

// ---- rows ----

const isField = (v) => isObj(v) && typeof v.offset === "string";

function firstSentence(note) {
  if (!note) return "";
  const s = note.replace(/\s+/g, " ").trim();
  const m = s.match(/^(.+?[.!?])(\s|$)/);
  let first = m ? m[1] : s;
  if (first.length > 200) first = first.slice(0, 197).replace(/\s+\S*$/, "") + "…";
  return first;
}

function checked(f) {
  if (f.verified === false) return "No";
  if (f.unverified_keys?.length) return `Yes, except ${f.unverified_keys.join(", ")}`;
  return "Yes";
}

const cell = (s) => String(s).replace(/\|/g, "\\|");

function keysText(f) {
  if (Array.isArray(f.keys)) return f.keys.map((k, i) => `${k} +${i}`).join(", ");
  if (isObj(f.keys)) return Object.entries(f.keys).filter(([k]) => !k.startsWith("_")).map(([k, v]) => `${k} +${v.replace(/^0x/, "0x")}`).join(", ");
  if (isObj(f.bits)) return `${Object.keys(f.bits).filter((k) => !k.startsWith("_")).length} named bits`;
  return "";
}

function sectionRows(section) {
  const sec = main[section];
  const rows = [];
  for (const [name, f] of Object.entries(sec)) {
    if (name.startsWith("_") || !isField(f)) continue;
    const old = fm26?.[section]?.[name];
    const fm26Offset = isField(old) ? (old.offset === f.offset ? "same" : old.offset) : "";
    rows.push({ name, f, fm26Offset, stored: storedAs(section, name) });
  }
  return rows;
}

// ---- output ----

const lines = [];
const p = (s = "") => lines.push(s);

p("# Game fields");
p();
p("<!-- Generated by `node scripts/fields-doc.mjs` from layouts/*.json and db/. Do not edit by hand. -->");
p();
p(`Every field FM Companion reads from the game's memory, with its offset in the newest FM27 layout (\`${byGame.FM27.id}\`).`);
p("The source of truth is `layouts/*.json`: each field there carries its full note on how it was found and checked.");
p("This page is our own record: offsets found with `fm-cli probe` and checked against the running game (see");
p("`docs/verification.md`). The field names follow tdg6661's FMCET Cheat Engine table and FMSuperScout (MIT); fields");
p("nobody has located yet are not listed.");
p();
p("- **Offset**: from the start of the object (or of its block, for keys). Every read goes through `ReadProcessMemory`.");
p("- **Checked**: `No` when the layout marks the field `\"verified\": false`; keys listed after \"except\" are unchecked.");
p(`- **FM26**: the offset in \`${byGame.FM26?.id ?? "-"}\` when the field exists there (\`same\` when unchanged). FM26 has not been checked against the game.`);
p("- **Stored in**: the SQLite column of the same name, when there is one. Some fields are read only to find others, or are stored under another name.");
p();

p("## Layouts");
p();
p("| Layout | Game | game_plugin.dll | Extends |");
p("| --- | --- | --- | --- |");
for (const l of Object.values(raw).sort((a, b) => a.id.localeCompare(b.id))) p(`| \`${l.id}\` | ${l.game} | ${l.module_version} | ${l.extends ? `\`${l.extends}\`` : ""} |`);
p();

let total = 0;
let unchecked = 0;
const body = [];
for (const section of Object.keys(main)) {
  if (SKIP.has(section) || !isObj(main[section])) continue;
  const rows = sectionRows(section);
  if (!rows.length) continue;
  body.push(`## ${section}`, "");
  const note = firstSentence(main[section]._note);
  if (note) body.push(cell(note), "");
  body.push("| Field | Offset | Type | Checked | FM26 | Stored in | Note |", "| --- | --- | --- | --- | --- | --- | --- |");
  for (const r of rows) {
    total++;
    if (r.f.verified === false) unchecked++;
    const keys = keysText(r.f);
    const note = [firstSentence(r.f._note), keys && `Keys: ${keys}.`].filter(Boolean).join(" ");
    body.push(`| \`${r.name}\` | ${r.f.offset} | ${r.f.type ?? ""} | ${cell(checked(r.f))} | ${r.fm26Offset} | ${r.stored ? `\`${r.stored}\`` : ""} | ${cell(note)} |`);
  }
  body.push("");
}

p(`${total} fields; ${total - unchecked} checked against the game, ${unchecked} not yet.`);
p();
lines.push(...body);

const text = lines.join("\n").replace(/\n+$/, "\n");
if (process.argv.includes("--check")) {
  let current = "";
  try {
    current = readFileSync(out, "utf8").replace(/\r\n/g, "\n");
  } catch {}
  if (current !== text) {
    console.error("docs/fields.md is out of date: run `node scripts/fields-doc.mjs`.");
    process.exit(1);
  }
  console.log("docs/fields.md is up to date.");
} else {
  writeFileSync(out, text);
  console.log(`Wrote docs/fields.md (${total} fields).`);
}
