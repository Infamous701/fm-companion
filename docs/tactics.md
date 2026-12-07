# Reading the user's tactic

Research for milestone 4 (Best XI). Goal: know the user's formation and the role in each slot, so the Best XI can use
the tactic they actually play instead of a shape the app picks. Done 2026-11-19 on FM27 27.1 (Xbox), save
`Test G - PSG` (manager Test G at Paris Saint-Germain). **Status (updated 2026-12-01): formation (schema 15), all 40 in-possession tactic roles (schema 16), picked XI (schema 17), and team mentality + 48 team instructions (schema 22) are decoded and read from Local `.fm` saves. Still open: Cloud saves (Xbox Connected Storage), active tactic selection when multiple tactics exist, and out-of-possession shape.**

## Summary

- The game's memory holds the tactic, but not in a form the scanner can find reliably (no class name, packed bytes,
  many copies, screen data that changes with every redraw). Set aside.
- The save file (`Documents\Sports Interactive\Football Manager 27\games\<save>.fm`) holds each tactic as a packed
  record that is found by its name and read without the game running. The formation reads cleanly from it.
- Players are referred to by a short internal ID that is also in each person object in memory (person + 0x8), so a
  scan can link the tactic's players to the database.

## The save file

- Header: `02 01 'fmf.'` and a few bytes, then about 1,221 zstd frames (magic `28 b5 2f fd`; the first at byte 0x1A).
  `Test G - PSG.fm`: 47.6 MB on disk, 208 MB decompressed. Each frame decodes on its own; the decompressed data is
  their concatenation. A pure-Rust decoder (`ruzstd` 0.7) reads it.
- Work was done on copies only. Nothing writes to a save.
- FM writes the file only when the game is saved, so the app would see the tactic as of the last save, not live edits.

## The tactic record

Found by searching the decompressed data for the tactic's name. Layout around it (offsets from the start of the
name's length field; the record is packed, so later offsets move when a string's length changes):

```
22 44 00 1b 01 00 00 00 <len u32> <name, UTF-8>   e.g. "Positive 4-3-3 DM Wide - Control Possession"
... 04 02 05 07 02 03 88 00 02 00 0a 10 01 22 64 80 00 00 ff <len> 00 00 00 <style name>  "Control Possession"
'TNOCD' (a style code)
then 22 slot records, each starting 44 00 02
```

The style becomes "Custom Control Possession" in memory once a preset is edited; the save kept the preset's style.

**Slot records.** 22 records = 11 slots x 2. The pair is the slot's **in-possession** then **out-of-possession**
position (FM27 sets the two shapes separately; the preset names say so too: "Control Possession 4-3-3 - 4-3-3" is
in possession - out of possession). Each record:

```
44 00 02 <position u16> <side u8> 00 00 01 01 <role?> 00 00 00 ...
```

- **Position:** one bit of a u16, in this order (confirmed for ST and AMC by the change below; the others fit the
  4-3-3 DM Wide shape the save holds):

  | Bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | | GK | SW | DR | DL | DC | WBR | WBL | DM | MR | ML | MC | AMR | AML | AMC | ST |

  This is not the order of the position ratings in the layout (`GK SW DL DC DR DM ML MC MR AML AMC AMR ST WBL WBR`).
- **Side:** 0x20 or 0x10 where the shape uses a position twice (the two DCs, the two MCs); 0 otherwise. Which value is
  left and which right is not known.
- **Role (probably):** the byte after `01 01`. It changed from 5 to 6 when the striker slot became AMC (FM gives the
  slot a default role there). Probably the role's number in the game's list for that position; not mapped to names.

The saved 4-3-3 DM Wide, in possession: GK, DR, DC (0x20), DC (0x10), DL, DM, MC (0x20), MC (0x10), AMR, AML, ST.

**The check (2026-11-19):** the user moved Ousmane Dembélé from ST to AMC on the in-possession shape and saved. The
tactic was renamed by the game to "Positive 4-3-3-0 DM Wide - Control Possession"; record 21 changed from ST (bit 14)
to AMC (bit 13) and its role byte from 5 to 6; record 22 (out of possession) stayed ST; the other 20 records were
unchanged.

**Other records.** The save held six records with the style code `TNOCD`: the user's tactic and preset templates of
the same style ("Control Possession 4-3-3 - 4-3-3"). Each tactic slot of the user (FM has three) is presumably a
record too; not checked.

## Players

- Every person object in memory has a short ID at **person + 0x8** (u32): for PSG, Marquinhos 7749,
  Kvaratskhelia 19603, Fabián 21968, Achraf Hakimi 22206, Ousmane Dembélé 25625, João Neves 27658, Désiré Doué 30229.
  Not the game's unique ID (`person_uid`), and not stored by the scan today.
- Before the tactic record the save has lists of 21 entries, each `02 <id u32>`, ending with the count `15 00 00 00`
  (21). The IDs are PSG players, in a different order in each list. Probably the squad's selection order or depth per
  slot; not decoded. The first memory test (a formation change) reordered five of them (Neves, Fabián, Doué,
  Dembélé, Kvaratskhelia).

## What the memory route found (for the record)

- RTTI classes `TACTICS_MANAGER` (one; holds the tactics folder path), `TACTIC_EDIT_SESSION` (three, owned by the
  manager), `GAME_TACTIC_INFO`, `TACTICS_CREATOR_ARRAY`, `PREPARED_TACTICS_CREATOR_ARRAY`: they hold **set pieces**
  (`DEFEND_CORNER_ROUTINE`, `DEFEND_FREE_KICK_EDGE_OF_AREA_ROUTINE`, taker slots), not the formation.
- The tactic is in memory as packed records like the save's, found by name: four identical copies of the edited
  tactic next to copies of the original preset. A role change did not alter them, so they are not the live copy.
- A whole-memory compare (3.7 GB snapshots; five snapshots ST / AMC alternating) narrowed 1.7 million changing
  spots to about 15,000. One block of per-player computed values, each record ending in the player's short ID, followed
  the move exactly (Dembélé's 87, 93 -> 85, 91 and 44 -> 22): values derived from the tactic, not the tactic.
- Conclusion: reading the tactic from memory would need a way to find an unnamed, moving structure each scan. The save
  file is simpler and steadier.

The tools used were throwaway (a memory text search, a memory dump and compare, a zstd decoder), kept outside the repo.

## Open

| Item | Status / What it needs |
|---|---|
| In-possession role -> role name | **Done (2026-11-22, schema 16)** — decoded via 64-bit role bitfield at `oop - 8..oop` (see below). |
| Picked XI (which player is in each slot) | **Done (2026-11-24, schema 17)** — decoded and stored in `picked_xi`. |
| Left and right (`side` 0x10 / 0x20) | **Done (2026-11-22)** — verified `0x00` centre, `0x10` left, `0x20` right. |
| Team mentality & instructions | **Done (2026-11-29, schema 22)** — mentality + 48 instruction bits decoded (see below). |
| Which record is the active tactic | **Open** — compare saves after switching between multiple user tactics. |
| Out-of-possession shape | **Open** — paired OOP slot records exist in the save; not wired into the app. |
| Cloud saves (Xbox Connected Storage) | **Open** — saves under `SystemAppData\wgs` are not decoded yet. |

## Step 3 research, later the same day (2026-11-19)

- **The saved tactic holds no players.** The eight lists of 21 `02 <id u32>` entries before the tactic record are
  set-piece taker rankings (the same 21 first-team players in eight different orders: corners, free kicks, penalties
  and so on). The slot records give positions and a role byte, not who plays. So the Squad screen does not need the
  short person ID (person + 0x8) to use the tactic; it picks the players itself.
- **Three tactics, stored twice.** The save holds six tactic records with the style code `TNOCD`: the same three
  records twice, byte for byte (183,246,341 and 184,094,354 in `Test G - PSG.fm` decompressed). The first of each
  three is the user's "Positive 4-3-3-0 DM Wide - Control Possession"; the other two are named like presets
  ("Control Possession 4-3-3 - 4-3-3"). Which one is the active tactic is not known yet.
- **Role byte.** The byte after `01 01` in a slot record is a small number that repeats across positions (GK 2, DC 2,
  DR 3, DM 4, MC 5 and 6, AMR 4, AML 4, ST 5 in the user's tactic), so it is an index within the position's role list,
  not a global role number. The order is not our `roles/fm27.json` order (MC would need an index 6 of 6 roles, 0-based).
  It needs the user's role names per slot to map.
- **Where the saves are.** Local saves: `Documents\Sports Interactive\Football Manager 27\games\<save name>.fm`
  (zstd frames, see above). The Xbox app's Cloud saves are in Connected Storage under
  `%LOCALAPPDATA%\Packages\SportsInteractive.FootballManager27_5w3tn6tb6stnm\SystemAppData\wgs\...\container.N` plus
  blob files named by GUID (1.3 GB on this machine); that format is not read yet. All the user's saves here are Local.

### The 5-2-3 save and the user's screenshots (2026-11-19, 14:53 save)

The user put a 5-2-3 tactic in slot 1 and saved. The first of the three records then read "Positive 5-2-3 DM Wide -
Custom Control Possession" (the other two unchanged), so **the first record is the tactic in the selected slot 1**.
Whether a different selected slot moves the active marker is not tested yet (the user was asked to select slot 2 and
save).

In possession (position, role byte, role on the screenshot), same save and screenshot:

| Slot | Byte | Role shown |
|---|---|---|
| GK | 2 | Ball-Playing Goalkeeper |
| WBR | 3 | AWB (Hakimi) |
| DC (side 0x20, 0x10) | 3, 3 | Wide Centre-Back, Wide Centre-Back |
| DC (no side, the middle one) | 7 | Ball-Playing Centre-Back |
| WBL | 4 | Inside Wing-Back |
| DM (0x20) | 5 | Deep-Lying Playmaker |
| DM (0x10) | 6 | Defensive Midfielder |
| AMR | 6 | Inside Winger |
| AML | 6 | Inside Forward |
| ST | 3 | Centre Forward (shown "CFD") |

The byte is **not a stable role number**: the middle centre-back of a back three is 7, while the preset 4-3-3's
two centre-backs are both 2 (and the earlier screenshot of the 4-3-3 shows two different roles that the save did not
yet hold). It probably indexes a list that depends on the shape. The two-byte mask after the role byte
(`01 00`, `04 00`, `02 00`, `10 00`, `80 00`, `00 04`, ...) is the same for different roles at a position, so it is not
the role either. **Decision: step 3 reads the positions only; each slot keeps using the player's best role there.**
Roles need a controlled experiment (every slot set to a known role, one shape) and stay in the Open table.

Also: the exported tactic file (`...\tactics\*.fmf`) holds only the name and a 249-byte header; it cannot help.

## Built (step 3, 2026-11-19)

Crate `fm-save` (`read_tactic`, `find_tactic`, `save_path`, `games_dirs`), the layout's `save_file.tactic` block, the
scan's last step (`fm-sync/src/tactic.rs`, a `tactic` line in the scan output), table `squad_tactic` (schema 15) and
`Store::squad_from`. Checked on the real saves: the PSG save reads "Positive 5-2-3 DM Wide - Custom Control Possession"
(`GK WBR DC DC WBL DM DC DM AMR ST AML`) in 0.5 s, the Journey save "Positive 4-3-3 DM Wide - Route One" in 2.6 s, a
real scan prints the tactic line, and the Squad screen shows the 5-2-3 with the user's players. The user has no tactic
slots; the "1" beside a tactic's name is its place in their list (a "+" adds another). If a second tactic is ever added,
how the game marks the one in use is untested; the reader takes the first.

## In-possession roles decoded (2026-11-22)

Controlled saves of `Test G - PSG.fm` across all 40 FM27 in-possession roles revealed where the role is stored:

- **Location:** the last 8 bytes of each in-possession slot record (`oop - 8..oop`, immediately before its paired
  out-of-possession `44 00 02` record) hold a little-endian `u64` bitfield.
- **Format:** exactly two bits are set in every observed role:
  - One duty/tier bit in `{21, 22, 23}` (`0x20`/`0x40`/`0x80` in byte 2).
  - One unique role bit in `0..63` identifying the role globally across all positions.
- **Side byte (`ip + 5`):** verified from the same saves — `0x00` is centre/sole slot, `0x10` is left, `0x20` is right.
- **All 40 FM27 IP roles** are recorded in `layouts/fm27-27.0.json` under `save_file.tactic.role_bits` (with
  `role_bytes_before_next: 8` and `role_ignore_bits: [21, 22, 23]`).
- **Wired end-to-end (schema 16):** `fm-save` decodes `SaveTactic.roles`, `fm-sync` stores them in
  `squad_tactic.roles`, and `Store::squad` scores each slot's Best XI assignment, depth list, cover verdict, and
  default transfer-target role in that slot's tactic role (falling back to each player's best role at the position
  when a slot's role is absent or unrecognised).

## Team mentality & instructions decoded (2026-11-29)

Controlled saves of `Test G - PSG.fm` (comparing Control Possession, Route One, and individual instruction toggles in FM27) revealed the team-instruction header immediately after the tactic name (`22 44 00 1b ... <name_len u32> <name>`):

- **Mentality (`mid + 14`):** `u8` 1–7 (`1` Very Defensive, `2` Defensive, `3` Cautious, `4` Balanced [verified], `5` Positive [verified], `6` Attacking, `7` Very Attacking).
- **Team Instructions (`mid + 18..30`, 12 bytes = 96-bit bitfield):** each active team instruction sets a dedicated bit, recorded in `layouts/fm27-27.0.json` under `save_file.tactic.instruction_bits` (48 verified bits):
  - In Possession: `1` Much More Direct Passing, `3` Shorter Passing, `4` More Direct Passing, `5` Pass Into Space, `6` Pass To Feet, `7` Play Through Press, `9` Hit Early Crosses, `11` Whipped Crosses, `12` Low Crosses, `13` Encourage Dribbling, `14` Discourage Dribbling, `15` Encourage Shots from Distance, `16` Discourage Shots from Distance, `17` Work Ball Into Box, `18` Play for Set Pieces, `19` More Expressive, `20` More Disciplined, `33` (+`35`) Distribute to Center-Backs, `38` Distribute Over Opposition Defense, `42` Distribute Quickly, `43` Slow Pace Down, `44` Short Goal Kicks, `45` Long Goal Kicks, `46` Much Higher Tempo, `47` Higher Tempo, `48` Lower Tempo, `51` Wider, `52` Narrower, `54` Counter, `55` Hold Shape, `78` Time Wasting More Often (`79` is Standard Time Wasting).
  - Out of Possession: `56` Much Higher Defensive Line, `57` Higher Defensive Line, `59` Lower Defensive Line, `61` High Press, `62` Mid Block, `63` Low Block, `65` Trigger Press Much More Often, `66` Trigger Press More Often, `67` Trigger Press Less Often, `68` Trigger Press Much Less Often, `69` Prevent Short GK Distribution, `70` Counter-Press, `71` Regroup, `72` Get Stuck In, `73` Stay On Feet, `77` Drop Off More (`76` is Balanced Defensive Line Behavior), `80` Trap Inside.
- **Wired end-to-end (schema 22):** `fm-save` decodes `SaveTactic.mentality` and `SaveTactic.instructions`, `fm-sync` stores them in `squad_tactic`, and `Store::squad_analysis` uses them for tactic-fit and per-player concerns on the Squad **Analysis** tab.

## Reading the tactic from memory (research and build, 2026-12-03)

Goal: read the tactic and picked XI from the running game instead of the `.fm` file, so Cloud saves work and edits
show before the game is saved. Done on FM27 27.1.1.0, save `Test G - PSG` (Local, so the file could be compared).
Tool: `fm-cli tactic-mem` (read-only; every offset is a command-line argument, not code).

**The live tactic object (no RTTI class):** about 0x7D0 bytes.

| Offset | What | Checked |
|---|---|---|
| +0xE0 | team instructions, 12 bytes, the save's bit layout (`88 00 02 00 0A 10 01 22 64 80 00 00` = the save's 11 instructions) | matches the save |
| +0xF8 | pointer to the style name string ("Custom Control Possession") | |
| +0x118 | 11 slot records, 0x48 bytes each (in possession) | live, see below |
| +0x778 | pointer to the tactic name string ("Positive 4-3-3 DM Wide - Control Possession") | |

Each slot record: **+0x00 position word** (low 16 bits: the save's position bit; bits 20-21: side, 1 left, 2 right; the
GK slot's word is exactly 1), +0x08 a vector (begin, end, capacity; probably the slot's player instructions), +0x20
the value 1, **+0x40 role word** (the save's 64-bit role value: one role bit and one duty bit 21-23). Mentality was
not found next to the instructions (the save keeps it 4 bytes before them; memory has zeros there).

**How it is reached:** instances of `.?AVPREPARED_TACTICS_CREATOR_ARRAY@simatch@@` (19 of them): **+0x8** is a pointer
list (begin, end) whose elements are live tactic objects, and **+0x28** holds the 11 picked short person IDs (u32,
`person + 0x8`, the save's picked-XI order; `0xFFFFFFFF` when none). The picked IDs say whose team an instance is:
7 held the user's XI, 2 the next opponent's, the rest none (templates). `TACTICS_MANAGER` +0x50 lists 19 more tactic
objects: the game's stock formations, not the user's.

**Live check (user edits, no save):**
1. The save file said DR Wing-Back, ST Centre Forward. Memory held that version and an "Inside Full-Back" one (a preset).
2. ST -> Poacher: the user's copies followed at once (the file did not).
3. ST -> False Nine and Doué (30229) -> Godts (29531) in the XI: four instances followed both (`GAME_TACTIC_INFO`-owned
   and edit-session ones); the picked IDs changed in the same four (and one with no tactic).
4. Three instances of the user's team kept older states (Centre Forward; Poacher; False Nine with Doué). Their
   `GAME_TACTIC_INFO` owners are listed in a `.?AVFIXED_BLOCK_MEMORY_BUFFER@sicore@@`: freed objects whose memory still
   holds old data. A reader must not take those.

**Built (2026-12-03):** the offsets are the layout section `tactic_memory` (in `fm27-27.0`, every field unverified).
`fm-scan::read_memory_tactics` reads every holder's listed tactic objects as raw words (fake-memory tests);
`fm-sync::tactic::choose_memory_tactic` keeps the copies whose picked XI is mostly players at the user's club, decodes
them with the save file's bit maps (`TacticFormat::position_name`, `role_name`, `instruction_names`), and takes the
version most copies agree on; a tie, no copy, or none readable falls back to the save file. Stored with
`squad_tactic.source = 'game'` (schema 26), mentality empty, no save time. Checked once on the PSG save: a scan into a
copy read "Positive 4-3-3 DM Wide - Custom Control Possession" from the game with ST False Nine and Godts in the XI
(both unsaved edits), the 11 instructions as in the save file.

**Cloud save (2026-12-04):** the Liverpool Cloud save read from memory once the user had picked an XI (it was empty at
first: then only the next opponent's XI, Stoke's, was in the holders, and nothing was taken). Shape, roles, XI and
instructions as the user set them.

**A cleared XI (2026-12-04, Liverpool Cloud save, 27.1.1.0):** FM cannot delete the only tactic, so the user unassigned
every player ("None Selected" in all 11 slots and the subs). The scan still stored the old XI: one holder kept the
Gegenpress tactic with the old XI (nothing in memory points to it: a freed snapshot), about 11 held the same tactic with
no XI, and the chooser counted only copies holding the user's players, so the snapshot won unopposed. Holders were read
in three states (`fm-cli tactic-mem --follow` with `--stride 48 --role-at 40`):

| | XI cleared | XI picked (Quick Pick) | Two days later |
|---|---|---|---|
| copies of the tactic with the new XI | 0 | 4 | 5 |
| copies of the tactic with no XI | 11 | 8 | 2 |
| the snapshot with the old XI | 1 | 1 | gone |
| holders listing **no tactic** | 2, both empty | 2 with the new XI, 1 with the opponent's | 1 with the new XI (`0xEC5661B470` throughout), 1 the opponent's (3 players changed), 1 empty |

So copies with no XI cannot be counted as "no XI": with an XI picked they still outnumber the copies holding it. The
holders that list no tactic (**selections**) followed the live XI in all three states, and none held the snapshot's.

**Rule (built 2026-12-04):** `fm-scan` returns those holders' picked IDs as `MemoryTactics.selections`;
`choose_memory_tactic` takes the XI from a selection holding mostly the user's players (the one most agree on; an even
split says nothing) and prefers the copies holding that XI when choosing the version; selections with none of the
user's players mean no XI is picked (stored as 11 empty entries, so the store knows the XI is empty rather than unknown; the scan line says "no XI picked"; the Squad screen shows the slots empty as FM does, "Not picked" and "No XI picked in FM", and the Analysis tab shows its own
best XI in the tactic's shape); with no selections at all, the chosen copy's XI is kept. The tactic itself still needs
at least one copy holding the user's players to be recognised: with a cleared XI and no snapshot left, the save file is
the fallback (for a Cloud save, a note asking for an XI to be picked). Tests: `the_xi_comes_from_the_live_selection`.

**Owning team short ID (2026-12-07, Liverpool Cloud save, 27.1.1.0):** Each team's live `PREPARED_TACTICS_CREATOR_ARRAY` sits inside a `std::map<team_short_id, ...>` node at `node + 0x1038`, with the team's `object.short_id` (`team + 0x8`, `u32`) at `node + 0x20` — i.e., `0x1018` bytes before the holder (`tactic_memory.team_short_id_back`). Checked on Liverpool's three teams: First Team `0x22B`, U21 `0x9908` (no XI picked), U18 `0x9909` (no XI picked). `TeamInfo.short_id` and `MemoryTactic.team_short_id` are now read, and `choose_memory_tactic` falls back to `team_short_id` when no copy holds the user's picked XI (and prefers the live team-map copy over a freed snapshot when the XI is cleared). Verified live by the user on 2026-12-07 across cleared XI, brand-new career without XI, match, and reload (`verified: true` in `layouts/fm27-27.0.json`).

**Open:** out-of-possession records (parked).
