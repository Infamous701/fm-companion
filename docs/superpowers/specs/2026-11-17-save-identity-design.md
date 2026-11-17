# Save identity: tell careers apart by the save's name

Status: proposed 2026-11-17. Approach A chosen by the user. Not built.

## Why

A "save" in the database (history, shortlists, notes, scans) is identified only by the human manager's name
(`save.manager_name`, `UNIQUE`; `choose_save` in `fm-sync`). The user can have several careers with the same
manager name, and the app must tell them apart on its own. Today they share one save: history mixes, shortlists and
notes are shared, and a scan from one can trigger the rewind rule on the other (`docs/design.md`, "Rewinding a save").

## What was found (research, 2026-11-17, FM27 27.0.1.0)

No random career ID exists in the game's single-instance objects (two days of one career against another career left
no candidate that was not a date, a pointer or heap bookkeeping). The game does hold the loaded save's file name:

- Class `.?AVSAVE_SYSTEM@@`, exactly one object. At `+0x28` is a pointer to an FM string object (the same
  "indirect string" convention as names: `strings::indirect`, text at `abi.string_text`).
- Aveley loaded: `G Infamous - Journey`. Liverpool loaded: `Test G - Liverpool`. After saving Aveley the value was
  unchanged (the string is rebuilt, so the pointer moves: read it every scan). The `(v05)`-style version labels are
  in memory elsewhere, not in this field.
- Not seen: what the game does for a new career saved under an existing name, "Save as", or a rename.

## Goals

- Two careers with the same manager name are two saves, with separate history, shortlists and notes, with no action
  from the user.
- Reloading an earlier point of the same career, or saving a new version of it, stays the same save.
- Nobody loses data: existing saves, lists, notes and history survive the change.

## Non-goals

- Merging two saves, or following a career across "Save as" or a rename (a new file name is a new save; backlog).
- Changing how the human manager is chosen (`--save` / the Settings box still choose the manager when several have a
  job; the word "save" there means that and stays).
- FM26 (its layout has no verified field; it keeps the manager-name behaviour).

Anti-goal: a migration or adoption that silently moves one career's lists onto another.

## Approaches considered

- **A. The save name is the identity (chosen).** The manager name becomes a label. Exact, one rule, no prompts.
  Trade-off: a rename or "Save as" starts a new save.
- **B. Keep the manager name, use the save name only to break ties.** Two code paths, and the mixing has happened by
  the time a collision is seen.
- **C. Ask the user whenever a scan looks like a new career.** Interrupts the user when an exact signal exists.

## Design

**Layout.** `layouts/fm27-27.0.json` gets a `save` section: `name`, class `.?AVSAVE_SYSTEM@@`, offset `0x28`, an
indirect FM string, `verified: true` (evidence recorded in `docs/verification.md`). Offsets stay in the layout file
only. `fm26-26.3.json` has no such section.

**Scan.** A reader like `read_clock`: find the class's single object (exactly one, else a problem and no name), read
the string, trim it, and treat an empty or unreadable string as "no name". `ScanData` gets `save_name:
Option<String>`; `fm-sync` fills it; `fm-cli scan` prints it beside the manager.

**Store, schema version 11.** `save` gets `save_name TEXT`. The `UNIQUE (manager_name)` constraint goes and a unique
index on `save_name` (where not null) comes in. SQLite cannot drop a table constraint in place, so the migration
rebuilds the table (new table, copy, drop, rename, with foreign keys off, which must be set outside the migration's
transaction). Every row keeps its `save_id`, so scans, lists, notes and history are untouched. A failed migration
leaves the database as it was (existing rule).

**Which save does a scan belong to** (`write_in`, replacing the `ON CONFLICT (manager_name)` insert):

1. With a save name: the save with that `save_name`; else the one save with this manager name and no save name yet
   (adopted: its `save_name` is set, once); else a new save. More than one unclaimed save with that manager name is
   not guessed: use the one with the newest scan.
2. Without a save name: the newest save with this manager name; else a new save with no save name.
3. The manager name is refreshed as a label on every scan.

The rewind rule, the default list and everything else keyed by `save_id` are unchanged.

**UI.** Wherever the manager name stands for the save today (the saves summary, `fm-cli db`), show the save name
first, then the manager. Regenerate `bindings.ts`.

## Tests

- Scan: the reader against a fake memory image (name read; no class; two objects; null pointer; empty; not UTF-8).
- Store: same manager name with two save names gives two saves with separate history, lists and notes; adoption
  happens once; no save name falls back to the manager name; the migration from a version 10 database keeps every
  row and every foreign key (and runs against a copy of the real backup, `fm-companion.db.bak-20261117`, as an
  ignored test); rewinding one save leaves the other alone (exists).
- Game (manual): scan Liverpool and Aveley after the upgrade on a copy of the old database; the lists and notes land on the right
  save; a second career with the same manager name (not yet tried) becomes its own save.

## Decision on renames (the user, 2026-11-17)

A rename or "Save as" starts a new save, as designed. The old save keeps its history, lists and notes but is no longer
the one the app shows, so the lists seem to vanish. A merge action ("this is the same career as...") is deferred to
`docs/backlog.md`. Not checked in the game: whether the field changes at once on a rename or at the next save.

## Known limits (go in `docs/design.md`)

A rename or "Save as" starts a new save. A career saved over an existing file keeps that file's save. Careers already
merged in an old database cannot be split: the first one scanned after the upgrade adopts the merged save.

## Left to the builder

The exact layout field shape, the migration's rebuild order, whether the unused `save.label` column should be reused
or left, wording in the UI.

## My calls (not the user's)

- The research command `fm-cli career-id` (`dump`, `diff`, `strings`) is throwaway: not committed. The method and
  findings go into `docs/verification.md`.
- A save name that cannot be read falls back to the manager name rather than refusing the scan.

## Addendum, 2026-11-17: Cloud and Local saves (approved by the user)

The game allows the same save name once in Cloud and once in Local, so two different careers can have the same save
name. Found by loading both (Test G at PSG, one saved in each) and comparing the save-name object:
`SAVE_SYSTEM + 0x78` is a 32-bit flag, 1 for a Cloud save and 0 for a Local one (Liverpool cloud 1, Aveley local 0,
PSG local 0, PSG cloud 1; unchanged when a day was played). The name and the paths in memory are identical for the
two PSG careers, so the flag is the only thing that tells them apart. The slot `+0x9C` looked like it might be the
same flag but is not (it read 0 for the Cloud PSG).

**Identity becomes (save name ignoring case, cloud flag).**
- Layout: `save.cloud` (u32 at `0x78`, class `.?AVSAVE_SYSTEM@@`, verified). The reader returns `cloud: Option<bool>`:
  0 is Local, 1 is Cloud, any other value or an unreadable slot is unknown with a problem (never guessed).
- Store, still schema version 11 (not released: nothing but copies of a backup has run it): `save.cloud INTEGER`
  (NULL = unknown), and the unique index is on `(save_name COLLATE NOCASE, COALESCE(cloud, -1))`.
- A scan with name N and flag C: the save with that name and flag; else, when C is known, the save with that name and
  no flag yet (it gets the flag); else the old save with the same manager name and no save name (adopted, getting
  the name and the flag); else a new save. With no flag (C unknown): the newest save with that name, whatever its
  flag; the rest as before. A stored flag is never overwritten with unknown.
- The summary card shows "Cloud" or "Local" beside the save name, so two saves with one name can be told apart.
- New limit: moving a career between Cloud and Local starts a new save, like a rename (the merge action in
  `docs/backlog.md` covers both).
