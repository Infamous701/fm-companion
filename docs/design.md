# FM companion app: project structure and database schema

Nov 10, 2026 · @Infamous701

## Summary

Milestone 1 is a Rust scanner on Windows that reads players, staff, clubs and teams from a running Football Manager save into one SQLite file. Everything after that is ordinary app development on top of that file.

The design rests on five decisions:

- **Two languages.** Rust for everything native (scanner, desktop shell, database access, key sending) and TypeScript with React for the UI.
- **Tauri 2 as the shell.** No local web server and no open port; the UI calls Rust through Tauri commands.
- **SQLite as the only data store.** The scanner writes it, the UI queries it. Each scan is a snapshot, so growth tracking falls out of the schema.
- **Offsets are data, not code.** Each game version has a layout file. A game patch means a new file, not a new build.
- **Read-only.** The scanner never writes to the game. "Open in FM" sends keystrokes to the game window and is the only feature that acts on the game.

The field names in this doc follow tdg6661's FMCET Cheat Engine table (a local extraction of it was used while
building milestone 1; it is not published, since the table is not ours to redistribute). Only fields with known
offsets there are in milestone 1.

## Architecture

Data moves in one direction: the scanner reads the game, writes SQLite, and the UI queries SQLite. The only path back to the game is the "Open in FM" key sender.

&#91;embedded content: architecture · 6 parts\]

The scanner, store and key sender are Rust crates compiled into the Tauri app, so nothing listens on a network port. The same scanner crates also build as a standalone command-line tool for development.

## Repository layout

One repository, with a Cargo workspace for the Rust crates and one UI package. Each crate has a single job, so the scanner can be built and tested without the desktop app.

```text
fm-companion/
  Cargo.toml                 Rust workspace
  crates/
    fm-layout/               Loads and validates game layout files (offsets as data)
    fm-memory/               Read-only process memory access
      src/windows.rs           OpenProcess, VirtualQueryEx, ReadProcessMemory
      src/macos.rs             In-process reads (milestone 3)
    fm-scan/                 Finds objects, decodes fields, builds typed records
    fm-store/                SQLite schema, migrations, bulk writes, queries
    fm-cli/                  Command-line scanner: scan, diagnose, probe
    fm-input/                "Open in FM": focus the game, send search keystrokes
  app/
    src-tauri/               Tauri shell: commands that call fm-scan, fm-store, fm-input
    src/                     React + TypeScript UI
      features/players/        Player list, filters, profile
      features/staff/
      features/clubs/
      features/squad/          Best XI, squad analysis, recommendations
      lib/models/              Scoring and valuation models (pure TypeScript)
      lib/query/               Filter definitions the UI builds (fm-store turns them into SQL)
  layouts/
    fm26-26.3.json           One file per game version
    fm27-27.0.json
  db/
    schema.sql               Version 1 schema
    migrations/
  docs/
    repin-guide.md           How to verify offsets after a game patch
  .github/workflows/         ci.yml runs the tests on Windows (built, #25); build and release for Windows and Mac not yet
```

| Crate | Depends on | Tested with |
| --- | --- | --- |
| `fm-layout` | nothing | Unit tests on the layout files |
| `fm-memory` | nothing | A fake memory image, so no game is needed |
| `fm-scan` | `fm-layout`, `fm-memory` | Recorded memory fixtures |
| `fm-store` | nothing | In-memory SQLite |
| `fm-cli` | all of the above | Manual runs against the game |
| `fm-input` | nothing | Manual runs against the game |

## Scanner design

The scanner recognises database objects in the game's heap by their class pointer, then reads fields at offsets from the layout file. This is the technique FMSuperScout uses on FM26 and FM27; the implementation here is new Rust code.

One scan runs these steps:

1. **Attach.** Find `fm.exe` and open it with read and query rights only. If access is denied, report that the game is running as administrator.
2. **Identify the version.** Read the file version of `game_plugin.dll` and pick the matching layout file. No match means the scan runs with the nearest layout and is flagged as unverified.
3. **Map memory.** List committed, private, read-write regions. These hold the game database.
4. **Find objects.** Split the regions into chunks and scan them in parallel. Every 8-byte value that points into `game_plugin.dll` is a candidate class pointer; a candidate is accepted when it matches a known class for player, staff, club or team.
5. **Decode.** For each accepted object, read its fields through the layout: names, dates, ability, attributes, contract.
6. **Link.** Follow contract to team to club to attach each person to a club, and team to competition for the division.
7. **Validate.** Drop records that fail sanity checks (ability outside 1 to 200, attributes outside 1 to 20, unreadable name). Remove duplicates by unique ID.
8. **Write.** Bulk-insert into SQLite in one transaction, then mark the scan complete.

Three rules keep it safe and debuggable:

- **Every read goes through the operating system.** A bad address returns an error instead of crashing anything.
- **A failed scan changes nothing.** The current-state tables are replaced only when a scan completes.
- **Diagnostics are built in.** `fm-cli diagnose` prints region counts, class pointer counts and timing. `fm-cli probe` dumps the memory around one object, which is how new fields such as club finances will be found.

| Platform | How memory is read | Status |
| --- | --- | --- |
| Windows | External process, `ReadProcessMemory` | Milestone 1 |
| Mac | A library loaded into the game at launch, reading its own process | Milestone 3; needs a Mac to build and test |

## Game layout files

Each game version gets one JSON file that names every field the scanner reads, with its offset and type. The scanner contains no offsets of its own.

```json
{
  "schema": 1,
  "id": "fm26-26.3",
  "game": "FM26",
  "module": "game_plugin.dll",
  "module_version": "26.3",
  "person": {
    "first_name": { "offset": "0x50", "type": "nested_string" },
    "birth_date": { "offset": "0x88", "type": "fm_date" },
    "contract":   { "offset": "0xA8", "type": "pointer" }
  },
  "contract": {
    "weekly_wage": { "offset": "0x20", "type": "u32" },
    "expires_on":  { "offset": "0x48", "type": "fm_date" }
  },
  "player": {
    "current_ability":   { "offset": "0x264", "type": "u16" },
    "potential_ability": { "offset": "0x266", "type": "u16" },
    "attributes": { "offset": "0x15F", "type": "u8_block_x5",
                    "keys": { "crossing": "0x0", "pace": "0x26" } }
  }
}
```

A newer version lists only what changed and inherits the rest:

```json
{
  "schema": 1,
  "id": "fm27-27.0",
  "game": "FM27",
  "module_version": "27.0",
  "extends": "fm26-26.3",
  "class_offsets": { "human_manager": "0x440" }
}
```

- **Field types** are a fixed list the scanner understands: `u8`, `u16`, `u32`, `pointer`, `fm_date`, `nested_string`, `indirect_string`, `u8_block`, `u8_block_x5` (attributes, stored on a 0-100 scale and shown divided by five) and `u8_map` (named bytes at given offsets, stored exactly as shown; used for staff tactical and chairman attributes).
- **Unverified fields** carry `"verified": false`. The app shows a warning when a scan depends on one.
- **Updates after a patch** ship as a new layout file. Later the app can download them, checked against a signature, without a new release.
- **Source of the current values.** Both files in the scaffold take their offsets from FMSuperScout's published layout (MIT licence), which credits tdg6661's Cheat Engine tables. This project has not verified them yet.

## Database schema

The schema has 19 tables in four groups, plus four views the UI queries. The full definition is in `schema.sql`; `fm-store`'s tests create it, write scans through it and run the sample filter query against it.

| Group | Table | Holds | Replaced on each scan |
| --- | --- | --- | --- |
| Scans | `save` | One row per career, keyed by manager name | No |
| Scans | `scan` | One row per scan: game version, layout used, in-game date, counts, status | No |
| Reference | `attribute` | Attribute names and their ids, kept stable across scans | No |
| Reference | `nation`, `competition` | Names and links | Yes |
| Reference | `club` | Name, nation; finance and facility columns left empty until their offsets are found | Yes |
| Reference | `team` | First team, reserves and youth teams of a club, with reputation and competition | Yes |
| People | `person` | Names, birth date, nation, hidden personality, name-uniqueness flag | Yes |
| People | `contract` | Club, team, wage, expiry, squad number, transfer status flags | Yes |
| People | `player` | Ability, potential, reputation, height, feet, value, computed scores | Yes |
| People | `player_position` | 15 position ratings per player | Yes |
| People | `player_attribute` | One row per player per attribute | Yes |
| People | `staff`, `staff_attribute` | Ability, reputation, preferred job, attributes | Yes |
| History | `person_snapshot` | Ability, potential, value and club per person per scan, written only on change | No |
| User data | `shortlist_list`, `shortlist_entry`, `person_note`, `filter_preset`, `setting`, `verification` | The user's own data | No |
| Internal | `schema_version` | Migration bookkeeping | No |

The choices that matter:

- **Attributes are rows, not columns.** A filter such as "pace at least 15" is an indexed lookup on `(attribute_id, value)`, and a new attribute needs no schema change. Each row holds a small integer id; the `attribute` table holds the names once and keeps ids stable across scans, and the `v_player_attribute` and `v_staff_attribute` views give the names back. A full FM27 save (217,617 players, 121,718 staff) is about 21 million attribute and position rows.
- **Current state and history are separate.** People tables are replaced wholesale by each completed scan. `person_snapshot` is append-only and stores a row only when ability, potential, value or club changed, so it stays small.
- **Rewinding a save is handled by date.** When a scan's in-game date is earlier than the latest one for that save, later snapshots are deleted first (only that save's; how a save is identified is in the next bullet). Reloading the same in-game day and playing it differently drops nothing (the changes are recorded as new rows). The scan rows themselves are kept; the app reads the latest scan by id, not by date.
- **A save is identified by the game's save name and its Cloud/Local flag** (the loaded save's file name, `save.save_name`, and `save.cloud`, schema version 11; the game allows one name in each of Cloud and Local), not by the manager's name, so two careers whose managers share a name, or even a save name, are two saves. `manager_name` is a label. A scan finds its save by the name (ignoring case) and flag (a known flag completes a save scanned without one; an unknown flag uses the newest save with that name); if no save has it, it adopts the one save with the same manager name and no save name yet (once, so existing lists, notes and history stay with the right career); otherwise it makes a new save. An adoption is reported as a scan warning, because it hands that save's lists and history to the career with the name (wrong if it is another career that shares the manager's name). If the name cannot be read (a layout without the field, such as FM26), the newest save with that manager name is used, and that scan never rewinds a save that has a name (it cannot tell whether it is the same career). Limits: a rename or "Save as" in the game, or moving a career between Cloud and Local, gives a new identity and so a new, empty save (the old one keeps its data; a merge action is in `docs/backlog.md`); careers already merged in an old database cannot be split, and the first one scanned adopts the merged save. Design and evidence: `docs/superpowers/specs/2026-11-17-save-identity-design.md`.
- **`name_is_unique` is computed at scan time.** "Open in FM" uses it to decide between an automatic jump and an assisted search.
- **Money is whole pounds**, as the game stores it. Currency conversion happens in the UI.
- **Views give the UI flat rows.** `v_player` and `v_club` join the tables once, so the filter builder only adds `WHERE` clauses.

The UI never sends SQL. It sends a structured `Query` (a list of `{field, op, value}` filters, a sort, a page), and `fm-store` builds the SQL: every field name is checked against a whitelist (a fixed column table, or an attribute, position or personality name the database knows), every value is bound as a parameter, and a filter with an unsupported operator or a value of the wrong shape is rejected before anything runs. NULL never matches a comparison. Ages are computed at the latest scan's in-game date.

Three details keep a 340,000-person database fast (measured on the real file, in `crates/fm-store/tests/real_db.rs`): a count query joins only the tables its filters use; filters on contract columns (club, division, wage) are answered as "is in the set of matching contracts", starting from the small side; and each scan ends by collecting statistics and computing each club's first-team size and strength.

Schema changes after version 1 are migrations in `db/migrations/`, applied in order when a database is opened (2 adds the verification table, 3 two indexes, 4 the club first-team columns). Opening an older file upgrades it in place; a newer file is refused.

A filter from the UI becomes a query like this:

```sql
SELECT v.*
FROM v_player v
JOIN v_player_attribute a ON a.person_uid = v.person_uid
                        AND a.attribute = 'pace' AND a.value >= 15
JOIN player_position pp ON pp.person_uid = v.person_uid
                        AND pp.position = 'ST' AND pp.rating >= 15
WHERE v.potential_ability >= 160
  AND v.expires_on < '2028-07-01'
ORDER BY v.potential_ability DESC
LIMIT 200;
```

## Build order

Milestone 1 ends when `fm-cli scan` fills the database from a live save and a spot-check of 20 players matches the game.

1. **Workspace and layout loader.** Create the Cargo workspace and `fm-layout`, with tests that both layout files load and that `extends` merges correctly.
2. **Memory access on Windows.** `fm-memory`: find the process, list regions, read bytes. Test against a fake memory image.
3. **Diagnose command.** `fm-cli diagnose` attaches to the game and prints the module version, region count and how many values point into `game_plugin.dll`. This is the first run against the real game.
4. **Object recognition.** Identify the class pointers for player, staff, club and team. This is the one step with real unknowns; see the risks below.
5. **Decode players.** Read name, birth date, ability and attributes. Compare 20 players with the game screen.
6. **Contracts, teams and clubs.** Follow the pointer chain and attach each person to a club and division.
7. **Staff.**
8. **Store.** `fm-store` applies the schema and bulk-writes a scan in one transaction, including snapshots.
9. **End-to-end scan.** `fm-cli scan` on a full save, with timing and counts.

Status (2026-11-10): steps 1 to 9 are built and run against FM27. A full save (217,623 players, 121,718 staff, 40,106 clubs) scans and writes in under a minute into a 659 MB database. What has and has not been checked against the game is in `docs/verification.md`. The formal 20-player spot-check of the stored data is deferred to the verification view in milestone 2.

Status (2026-12-01): milestones 1, 2, 4 (including Squad Analysis and tactic instructions) and 6 (club finances and facilities) are built (SQLite schema v23). Milestone 3 (Mac scanner, `docs/macos.md`) and milestone 5 ("Open in FM") are parked. What is deferred, open or unchecked is in `docs/backlog.md`; the public release checklist is in `docs/release-plan.md`.

| Milestone | Delivers | Status |
| --- | --- | --- |
| 1 | Windows scanner writing players, staff and clubs to SQLite | Done |
| 2 | Desktop app: player, staff and club lists with stacked filters, profiles, shortlist | Done |
| 3 | Mac scanner | Parked (no Mac) |
| 4 | Best XI, squad analysis, recommended players and staff | Done |
| 5 | "Open in FM" search hand-off | Parked (2026-11-28) |
| 6 | Club finances and facilities, once their offsets are found | Done |

## Risks and open questions

The largest risk, object recognition (step 4), is resolved: `game_plugin.dll` ships MSVC RTTI type names, so each class is matched by name (`ACTUAL_PLAYER@db`, `CLUB@db`, ...) with its class offset as a cross-check.

| Risk | Why it matters | How it is handled |
| --- | --- | --- |
| Object recognition | The Cheat Engine table's logic for this is encoded and was not decoded. | Resolved. Candidate vtables are checked through their RTTI Complete Object Locator; classes are matched by type name from the layout, and a class offset that does not match is reported instead of guessed. |
| Base pointer alignment | The known offsets are relative to bases defined by the tools they came from. A wrong base shifts every field. | Resolved. Person fields are read from the person vtable slot, player and staff block fields from the object start (slot minus class offset); confirmed by player and staff profiles matching the game. |
| Game patches | Any patch can move offsets. | Layout files are versioned; a version mismatch is flagged on every scan. Matching by class name survives patches that move class offsets. The scan's counts (unreadable people, unplaced contracts) show breakage at once. |
| Database size | A full FM27 save is about 21 million attribute and position rows. | Attribute names are stored once as small ids; secondary indexes are dropped and rebuilt around the bulk load. 659 MB, about 40 s to write. |
| Unverified fields | Some fields cannot be checked on screen (hidden attributes) or only as ranges (player value). | Each is marked in the layout (`verified`, `unverified_keys`) and listed in `docs/verification.md`; the UI is to mark them. |
| Club finance offsets | Balance, transfer and wage budgets and the payroll verified against the user's Finances screen (2026-12-05). | See `docs/verification.md`. |
| Season statistics from a file | The game keeps them in its Temporary folder, not in memory; memory holds only the index of file offsets. A stale or foreign file would give wrong numbers. | The file is opened read-only; offsets off a record boundary are counted and over 10% fails the read (a scan warning, the rest of the scan is written). Checked against the Career screen for two players (2026-12-05); see `docs/season-stats.md`. |
| Mac | Needs a library loaded into the game and a Mac for every build and test. | Deferred to milestone 3; the crate boundary keeps it separate. |
| Unsigned builds | Windows and macOS warn users about unsigned apps. | Decide on certificates before the first public release. |

Open questions:

- [x] Development target: FM27, version 27.0.0.2493426 (match engine v27.0.0.0), using layout fm27-27.0. Confirmed: `game_plugin.dll` on disk reads 27.0.0.0, an exact match for the layout.
- [x] Do you have a Mac available for milestone 3? No (2026-11-17). Milestone 3 is parked until one is available.
- [x] Is this for personal use, or will it be released publicly? Public Windows release (decided 2026-12-01; see `docs/release-plan.md`).
- [ ] Will you contact tdg6661 about the club and competition offsets?
