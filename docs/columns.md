# More table columns

Goal: any field the app knows about (the `field_catalogue` in `fm-store`: the fixed columns, every
attribute, position rating and hidden personality value) can be shown as a column in the Players table,
and later in the Staff and Clubs tables.

Branch: `claude/more-columns`. Status per item: `[ ]` not started, `[~]` in progress, `[x]` done
(built and checked in the app), with notes on what was verified.

## Where things are today

- The table's columns are a fixed list: `COLUMNS` in `app/src/views/Players.tsx` (11 columns).
- The list query returns a fixed struct: `PlayerRow`, filled by `list_players` in
  `crates/fm-store/src/query.rs`.
- `field_catalogue(subject)` in the same file already lists every field, and filters and sorts already
  turn those keys into SQL from a whitelist.
- Column order and widths: `app/src/lib/columns.ts`, `lib/useColumnLayout.ts`. `normalizeOrder` already
  handles columns added after a layout was saved, and unknown widths fall back to `FALLBACK_WIDTH`.

## Step 1: any field can be a column (backend)

- [x] `Query` takes `columns: Vec<String>`, checked against `field_catalogue` (an unknown key is an
      error, as it is for filters). The UI never sends SQL.
- [x] `PlayerRow` keeps its fixed fields and gains `extra`: the values of the asked-for columns.
- [x] The extra values come from a second query for the page's IDs only (`WHERE person_uid IN (...)`),
      so the main query (count, filter, sort over the whole table) costs the same however many columns
      are shown.
- [x] Sorting by an extra column works (sort already uses the same keys).
- [x] Tests in `fm-store`: extra columns are returned for every kind (attribute, position, personality,
      fixed); an unknown key is refused; the `real_db` timings with 30 extra columns.
- [x] Bindings regenerated (`UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`).

Verified: 31 `fm-store` query tests pass (two new). Real database (217,617 players, release build): 35 extra
columns add about 4 ms to a 50-row page and about 48 ms to a 500-row page; with a pace filter 80 ms in all.
Bindings regenerated; the UI type-checks. Nothing in the UI uses `columns` yet (step 2).

## Step 2: columns built from the field list (UI)

- [x] The hand-written columns stay (name, nation, club, division, position, CA, PA, value, wage,
      expires) for their special cells.
- [x] Every other field becomes a column made from its `FieldDef`; the `kind` picks the cell
      (attributes, position ratings and personality: coloured by how good the value is; numbers with
      separators; dates; yes/no; text). Logic in `app/src/lib/fieldColumns.ts`, wired in `views/Players.tsx`.
- [x] Default widths by kind in `fieldColumns.ts` (attributes 104px, not 48: the heading needs the room).
- [x] Shown columns are sent with the list query (`wantedKey`); a change of shown columns refetches the page.
      A saved column whose field no longer exists is not asked for.
- [x] Saved column choices from before this change still load (the saved list only holds built-in keys).
- [x] A stop-gap "Add a column" picker (grouped `<select>`) in the Columns menu, so the columns can be
      reached before step 3 replaces it.

Verified: `tsc`, `npm run build`, and 203 front-end tests pass (new: `lib/fieldColumns.test.ts`).
**Not yet checked in the real window.** The app that was running held the old backend, so the new
columns were not seen on screen. To check: restart `npm run tauri dev`, open Columns, add "Pace" and
"ST", and confirm the values show, sort (click the heading) and survive a restart.

## Step 3: a Columns menu that copes with ~100 fields

- [x] A search box at the top of the menu: every word must fit; exact heading first, then a heading or
      word that starts with it, then the heading, the field's full name or its group. Logic in
      `app/src/lib/columnMenu.ts` (the match is its own, not `Suggest`'s, which asks the database).
- [x] Fields grouped as the catalogue groups them (Identity, Ability, Condition, Contract, Attributes,
      Positions, Personality), collapsible, with "n of m" shown per group.
- [x] A "Shown" section first, which keeps the drag-to-reorder (rows are only the shown columns now; the
      keyboard arrows step past hidden columns).
- [x] "Reset to default": the default columns, order and widths (it used to keep the shown columns).
- [x] The stop-gap "Add a column" picker from step 2 is gone.

Verified: `tsc`, `npm run build`, 212 front-end tests (new: `lib/columnMenu.test.ts`).
**Not yet checked in the real window**: restart `npm run tauri dev`, open Columns, type "pace", tick it,
clear the search, drag it in the Shown list, open the Attributes group, press Reset to default.

## Step 4: quicker ways to add columns (follow-up)

- [x] Column sets: one click for Technical, Mental, Physical, Goalkeeping, Position ratings (`lib/columnSets.ts`,
      buttons at the top of the Columns menu, each with "n/m" shown; a click adds the missing columns at the
      end, and a click when all are shown removes just those). Built from the profile's groups in `groups.ts`.
      Verified: `tsc`, build, 219 tests (new: `columnSets.test.ts`). Not yet seen in the window.
- [x] Saved views: filters, sort and columns saved together under a name. A **Views** button beside Columns
      opens the list: click a view to apply it (filters, sort, and the columns in their order; a tick marks the
      view the table is showing exactly), save the table as it is under a name (the same name replaces that
      view), delete with a second click. Stored in the existing preset table: `PresetDef` gained `columns`
      (no migration; a preset saved before this loads with no columns and leaves the table’s columns alone), and
      `preset_save` refuses columns a list cannot return. App commands `presets`, `preset_save`,
      `preset_delete`; logic in `lib/views.ts`, menu in `components/ViewsMenu.tsx`. Widths are not part of a
      view (they stay the viewer’s own). Views are for the Players list; staff and club lists get theirs with
      step 5 of the main plan. Verified: Rust tests (2 new), `tsc`, build, 246 front-end tests (10 new).
      **Not yet tried in the window** (restart `npm run tauri dev`: the app needs the new commands).
- [x] Header right-click menu (an earlier version was reverted, then restored with changes): **Add column ->**
      opens a field picker (a search box, or every field by group; Enter picks the first match) and the chosen
      column lands straight after the heading that was clicked; **Hide column** (not on Name, which is pinned);
      **Reset columns** (the default columns, order and widths, as the Columns menu’s "Reset to default"). Also opens
      from the keyboard (menu key or Shift+F10 on a heading). `components/ContextMenu.tsx`,
      `components/ColumnPicker.tsx`, `insertAfter` in `lib/columns.ts`. Verified: `tsc`, build, 262 tests.
      **Not yet tried in the window.**
- [x] A filter chip on a field that is not shown offers "+ Column" (an offer, never added by itself; the
      button disappears once the column is shown, and is absent for Name and for fields that cannot be
      columns). `columnOffer` in `lib/columnMenu.ts`, button in `components/FilterChips.tsx`; the column
      is added at the end. Made compact: the chip's button is an icon-only "+" (tooltip names the column), and
      when two or more filtered fields could be columns, a "+ N columns" button beside "Clear all" adds them
      all (`offeredFields`). Verified: `tsc`, build, 224 tests. Not yet seen in the window.
- [x] Search-box syntax `col fin,dri,pac` (`lib/command.ts`): also `cols`, `column`, `columns`, glued with `:` or
      `=`, a list may carry on after a comma and a space, and quoted names keep their spaces. Fields are found
      the way a filter’s are (a start, initials, a position); Name and repeats are ignored. It works alone or among
      filters (`pa 150- col fin,dri`); the dropdown previews "Enter shows columns: …". A line with a bad field
      is an error that says so (`Columns: no field is called "zzz"`), and a line that reads as nothing is still a
      name search. Requests wait for the field list, so it also works from another screen. Verified: `tsc`,
      build, 257 tests (11 new). **Not yet tried in the window.**

## Step 5: wide tables (follow-up)

- [x] Compact headers: short attribute labels (Fin, Dri, Pac) with the full name as a tooltip and as the
      button's accessible name. The table of short names is `lib/shortNames.ts` (player and staff attributes);
      `shortNames.test.ts` checks every attribute of the groups has one, none repeat within players or staff,
      and none clash with "Pos". Positioning is "Posn", dirtiness "Drt", so they do not clash with the Pos
      column or directness. Attribute columns default to 60px (104px for one with no short name). The Columns
      menu, search and chips keep full names. Verified: `tsc`, build, 228 tests.
- [x] Found while checking: dragging a heading did not scroll the table sideways, so a column could not be
      moved past the edge of the screen. Now the table scrolls while the pointer is within 64px of its edge
      (or over the pinned Name column, to scroll left), faster nearer the edge (`lib/autoScroll.ts`); the
      dragged heading stays under the pointer and the drop line is re-measured as the table scrolls.
      Verified: `tsc`, build, 233 tests (the scroll speed). **Not yet tried in the window.**
- [x] The Columns menu shows each attribute’s acronym beside its name (Shown list, groups, search results), and a
      search finds it by acronym (an exact acronym ranks first). Verified: `tsc`, build, 236 tests.
- [ ] Check horizontal scrolling and the sticky Name column with 30+ columns. **Not done**: needs the real
      window. By reading the CSS, the heading row (`table.list th`) and the Name column (`td.pin`, `th.pin`)
      are already sticky. To check: add the Technical, Mental and Physical sets (36 columns), then scroll
      sideways and down; Name and the headings should stay in view; drag a heading to move it and check
      the drop line sits on the column edge while scrolled sideways; double-click an edge to fit.

## Later

- [ ] Staff and club lists use the same code (`field_catalogue` already takes a `Subject`), with step 5
      of the main plan.

## Sorting by several columns (added later)

- [x] The table sorts by up to three columns. **Click** a heading: sorts by it alone (on the first sort’s column it
      turns that sort around and keeps the others). **Shift+click**: adds it as the next sort; on a column that is
      already a sort it turns it around, then takes it out; a fourth takes the last place. Headings show 1, 2, 3
      beside their arrows. `lib/sorting.ts`. Saved sorts from before (one sort) still load. Saved views keep all the
      sorts (`then_by`).
- [x] Backend: `Query.sort` + `then_by` (at most 3 together, no column twice, `then_by` only with a `sort`).
      A multi-column sort whose first column is indexed (CA, PA, value, an attribute, a position) first finds the
      first column’s value at the end of the page and leaves out rows below it; without that SQLite sorted every row
      (PA then CA: 1.8 s). Real database, 217,617 players: PA then CA 3.6 ms; PA, CA, age 3.1 ms; pace then finishing
      10 ms; pace, finishing, ST rating 11 ms. A sort whose first column has no index (age, club, nation...) with no
      filter is slow with one level too (age alone 1.6 s) and a second level adds about half a second.
      Verified: Rust tests (6 new; every page of several multi-column sorts equals a slice of the full list),
      `tsc`, build, 290 front-end tests. **Not yet tried in the window.**
