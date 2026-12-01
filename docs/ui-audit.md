# UI & Frontend Audit Tracker

Full-app review of all screens (`Players`, `Staff`, `Clubs`, `Shortlists`, `Database`, `StartScreen`), drawers & profiles (`Player`, `Staff`, `Club`, `Nation`, `Compare`, `CompareTray`), popups & menus (`SearchBar`, `ColumnsMenu`, `ViewsMenu`, `HeaderMenu`, `Star`, `SelectionBar`, `Suggest`, `Dropdown`), `SettingsDialog`, and all 8 CSS stylesheets + 10 theme palettes.

- **Audited commit**: `2c83bf0` (2026-12-01)
- **Method**: Static audit of `app/src/**` + WCAG contrast calculations across all 10 palettes + live Windows desktop verification via WebView2 CDP against an isolated scratch DB copy.
- **Note**: Squad-specific issues were already resolved in `14b3f78` and `2c83bf0`; this tracker covers the remaining app-wide findings.

## Progress Summary

| Batch | Focus | Items | Status |
|---|---|---|---|
| **Batch A** | Critical Functional, Layering & State Bugs | A1–A5 | Done (5/5) |
| **Batch B** | Cross-Screen Consistency, Settings Clipping & Copy Polish | B1–B4 | Open |
| **Batch C** | Popups, Keyboard Navigation & Accessibility | C1–C2 | Open |
| **Batch D** | CSS Design System, Theme Contrast & Responsive Layout | D1–D4 | Open |

---

## Batch A — Critical Functional, Layering & State Bugs

### A1. Wage Filter Value Corruption (`52×` / `4.33×` error on Monthly / Yearly) — **Fixed**
- [x] **Fix `boxText()` wage period conversion** (`app/src/lib/sheet.ts:84-88`, `app/src/lib/money.ts:78-86`): `boxText()` now multiplies by `unitsPerPound(def.key, money)` so weekly, monthly, and yearly wages round-trip cleanly with `parseValue()`, and `abbreviate()` now uses rounded boundary thresholds (`999.5`, `999_500`, `999_500_000`) so values like `€999,975.6` display as `1M` instead of `1000K`.
- [x] **Fix FilterPanel wage field label** (`app/src/components/FilterPanel.tsx:33`): Added `wage: "Wage"` to `SHEET_NAMES` so the row renders `Wage (€ /yr, K/M)` instead of `Weekly Wage (€ /yr, K/M)`.
- [x] **Fix wage filter chip text** (`app/src/lib/filters.ts:177, 209, 229, 295`): Regular `wage` and `wage_max_or_null` chips now render `Wage ≤ €1M/yr` (with the active period suffix `/wk`, `/mo`, `/yr`).

### A2. Modal, Drawer & Global Shortcut Layering — **Fixed**
- [x] **Coordinate stacked focus traps & Escape handling** (`app/src/lib/useFocusTrap.ts`, `app/src/components/Drawer.tsx`, `app/src/components/SettingsDialog.tsx`): Added a LIFO modal-layer stack (`useModalLayer`, `isTopModalLayer`, `hasOpenModalLayer`, `hasBlockingModal`) so only the topmost layer traps `Tab` or closes on `Escape`.
- [x] **Clean up Compare drawer & HeaderMenu when `Players`/`Staff` become hidden** (`app/src/views/Players.tsx`, `app/src/views/Staff.tsx`): `!active` now resets `openUid`, `compare`, and `headerMenu`.
- [x] **Guard `Players` paging shortcuts with `active`** (`app/src/views/Players.tsx`, `app/src/views/Staff.tsx`, `app/src/views/Clubs.tsx`): Added `if (!active) return` on `Players` and `hasOpenModalLayer()` / `compare !== null` guards across `Players`, `Staff`, and `Clubs`.
- [x] **Fix Nation drawer & CompareTraySheet DOM stacking order** (`app/src/App.tsx`): Moved `<CompareTraySheet>` and the `nationUid` `<Drawer>` after `</main>` so they stack above `<main>` drawers, and cleared `nationUid` on view switches and non-nation search navigation.
- [x] **Guard global shortcuts (`Ctrl+K`, `/`, `Ctrl+,`, `Alt+1..6`) and `SearchBar`/`StartScreen` keys**: `SearchBar` calls `e.preventDefault()` / `e.stopPropagation()` on `Escape`; `TopBar` and `SearchBar` ignore global shortcuts while `hasBlockingModal()` is true (`SettingsDialog` / `StartScreen`); `StartScreen` registers a blocking modal layer while visible and doesn't `skip()` when pressing `Enter` on focused buttons (stale `.start` `stopPropagation` removed).
- [x] **Fix ArrowUp/ArrowDown collisions in `Drawer` and `WithPlaceProfile`** (`app/src/components/Drawer.tsx`, `app/src/components/ClubProfileView.tsx`): `Drawer` now checks `!e.defaultPrevented` and `t.isContentEditable`; `WithPlaceProfile` pauses outer stepping via `DrawerStepLock` context (hiding the `↑ ↓ previous / next` bar hint) instead of blocking arrow keys globally in capture phase.

### A3. Stale State Across Rescans, Save Switches & Profile Stepping — **Fixed**
- [x] **Fix `NoteBox` async cross-profile race & error leak** (`app/src/components/NoteBox.tsx`): Gated post-await `stored`/`status`/`problem` updates against `activeUid` + mount state, cleared `problem`/`loadError` on `uid` change, kept box disabled with an alert if `personLists` load fails instead of coercing to `""`, and handled `Escape` in `<textarea>` to revert/close the note editor without closing the Drawer.
- [x] **Eliminate blank drawer flicker / stale `null` flash when stepping profiles** (`app/src/views/Players.tsx`, `app/src/views/Staff.tsx`, `app/src/components/ClubProfileView.tsx`, `app/src/components/NationalProfileView.tsx`): Reset `profile` to `undefined` whenever `uid` changes (while preserving the displayed profile during same-`uid` `dataVersion` rescans), and reconciled `ClubProfileView`'s selected `team` if `cp.teams` changes after a rescan.
- [x] **Reset/invalidate caches & sync mounted screens on `dataVersion` / save switch**:
  - `Players.tsx` / `Staff.tsx`: Scoped `useSelection` reset key with `${lockedKey}:${dataVersion}:${gender}`.
  - `compareTray.tsx`: Cleared CompareTray automatically when `save_id` changes across saves (while preserving it across same-save rescans).
  - `PlayerProfileView.tsx`: Included `dataVersion` in `focusCache` key and effect dependencies.
  - `Suggest.tsx`: Included `dataVersion` in `useSuggestions` dependencies.
  - `useSavedViews.ts`: Reloaded on `dataVersion` and added cross-instance `notifySavedViews(subject)` so saving/deleting a view on Shortlists immediately updates mounted Players/Staff views.
  - `persist.ts`, `Players.tsx`, `Staff.tsx`, `Clubs.tsx`, `FilterPanel.tsx`: Added `subscribeJson` so `panel.width` and `panel.sections` stay synced live across mounted list screens.

### A4. Filter Panel Input, Placeholder & Clear-All Bugs — **Fixed**
- [x] **Allow negative Club `Balance` filters & fix negative money sign placement** (`app/src/lib/filters.ts`, `app/src/lib/money.ts`): `parseAmount(text, allowNegative)` now accepts leading `-` (including `-€5M` / `€-5M`) for signed money fields (`balance`), and `formatMoney`/`formatWage`/`formatPounds` place `-` before the currency symbol (`-€5M`).
- [x] **Reset `BoundBox`/`TextBox` drafts, errors, pending debounces & `PositionPicker` state on external clears / Saved Views** (`app/src/components/FilterPanel.tsx`): Added `delay.cancel()` and `ClearSeqContext` + external change detection so Clear all, section clear, chip removal, and Saved Views cancel pending 350ms timers and clear stale drafts/errors/pinned roles; successful `Enter` also clears `draft`.
- [x] **Fix `"Jump to a field"` Enter-to-focus for Dropdowns** (`app/src/components/FilterPanel.tsx`): Replaced stale `select` selectors with `button.dd-trigger` / row buttons.
- [x] **Add `1`–`20` placeholders for `role_any.*`, `job.*`, `job_pa.*`, `will.*`** (`app/src/lib/sheet.ts`): Expanded `boundPlaceholder()` regex to cover `role_any*`, `job.*`, `job_pa.*`, and `will.*`.
- [x] **Unblock non-date Player Quick Filters when `today === ""`** (`app/src/components/FilterPanel.tsx`): Removed blanket `quickReady` gate so each quick filter uses its own `isAvailable(q, quick)` check (only `contract-ending` requires `today`).

### A5. SearchBar, CompareSheet, PhotosCard & Profile Edge Bugs — **Fixed**
- [x] **Fix `SearchBar` state, duplicate errors, regex, recent-search scoping & popover overlap** (`app/src/components/SearchBar.tsx`, `app/src/lib/history.ts`, `app/src/components/Popover.tsx`):
  - `clear()` now resets `staffHits`; stale hits are cleared while debouncing/fetching so `"Searching…"` displays reliably and stale hits cannot be clicked; escaped dot in `/^(attr|pos|personality)\./`; deduplicated error rendering between Players empty state and `parsedHint`.
  - Remembered non-player search targets (`searchTargetOf` in `history.ts`, displayed with a `Staff`/`Club` pill) so re-running a Staff/Club recent search from Players fetches that screen's catalogue and navigates there properly.
  - Added `closeOpenPopovers()` (and capture-phase outside click) in `Popover.tsx` so opening `SearchBar` closes any open `Columns`/`Views` popover.
- [x] **Fix `CompareSheet` null age & prop sync** (`app/src/lib/compare.ts`, `app/src/components/CompareSheet.tsx`): Guarded `p.person.age ?? "–"` (no `"null · ST"`) and synced `ids` state when `uids` changes.
- [x] **Fix silent fallbacks & edge crashes**:
  - `PlayerProfileView.tsx`: Tracks `focusStatus` (`"idle" | "loading" | "error"`) so `"Role focus…"` shows while fetching and `"Role focus unavailable (showing Typical)"` shows on error instead of silently pretending Typical numbers are role-focused.
  - `StaffJobsCard.tsx`: Disables `"Preferred"` with a clear tooltip (and keeps `"Best Role"` active) when no job meets `willing >= 10`.
  - `NationalProfileView.tsx`: Says `"has no national team"` when `gender === "both"`.
  - `PhotosCard.tsx`: Handles non-`Error` string IPC rejections cleanly.
  - `Dropdown.tsx`: Safely handles empty `options` without throwing `TypeError`.
  - `Players.tsx` & `Staff.tsx`: `resetColumns()` resets `forceGenderCol` to `false`.
  - `SelectionBar.tsx`: Catches `onSelectAll()` rejections and renders `.sel-problem` alert feedback.

---

## Batch B — Cross-Screen Consistency, Settings Clipping & Copy Polish

### B1. Staff Job Score Precision (2 Decimals Everywhere)
- [ ] **Standardize staff job scores to 2 decimals** (`app/src/lib/fieldColumns.ts:71`, `app/src/lib/compare.ts:287-288`, `app/src/components/CompareSheet.tsx:250`): Change `job.*`, `job_pa.*`, `best_job_score`, and Staff Compare scores from `toFixed(1)` to `toFixed(2)` to match `StaffJobsCard.tsx:149` and player role scores app-wide.

### B2. Settings Modal Clipping & Clarity
- [ ] **Fix Settings modal clipping `"Choose folder..."` on 1080p** (`app/src/styles/tables.css:1222`): Increase `.modal` `max-height` from `min(720px, 92vh)` to `min(820px, 92vh)` (or tighten vertical padding slightly) so all settings fit cleanly without clipping the bottom button (`audit-settings.png`).
- [ ] **Surface active currency conversion rates** (`app/src/components/SettingsDialog.tsx:90-105`): Show the active EUR/USD rate (or allow editing the already-persisted custom `rate.EUR` / `rate.USD`), normalize curly vs straight apostrophes (`game’s` vs `game's`), and fix `PhotosCard.tsx:60` rendering an `<h2>` inside `<h3>Pictures</h3>`.

### B3. Cross-Screen Table, Profile, Compare & Shortlists Parity
- [ ] **Bring `Clubs` screen to parity with `Players`/`Staff`**:
  - Style Club Name with `.cell-name` and Division with `.sub` (`app/src/views/Clubs.tsx:62, 69`).
  - Pass `nameLead={listBadges}` (or match badge offset) instead of hardcoded `nameLead={false}` (`Clubs.tsx:481`).
  - Add `nation_code` fallback in `Clubs.tsx:90` and `Staff.tsx:84` (matching `Players.tsx:88`).
  - Keep `Clubs` mounted or preserve page/scroll state across tab switches (`App.tsx:124-135`).
- [ ] **Restore `CompareTrayBar` on Shortlists & Database, and label its kind**:
  - `app/src/styles/shortlists-compare.css:494-496`: Don't hide `.list-meta.scoped .list-spacer` when a compare tray is active; render `CompareTrayBar` on `Summary` and empty `Shortlists` (`nobody === true`).
  - `app/src/components/CompareTray.tsx:19`: Show `"Compare players 2/5"` / `"Compare staff 2/5"` so users know why the other kind's Compare actions are disabled.
- [ ] **`CompareSheet` parity**:
  - Show wage period suffix (`/wk`, `/mo`, `/yr`) matching profiles (`CompareSheet.tsx:92`, `lib/compare.ts:203, 273`).
  - Make avatar/badge visibility consistent with profile drawers (not tied to `"Photos in lists"`), add `<Star>` in headers, add `Peak forecast` / tooltip on `3-yr forecast`, and make Player `Age` sortable like Staff `Age`.
  - Align `.seg` ARIA role (`radiogroup`/`radio` vs `group`/`aria-pressed`) with Profiles & Settings, and align en-dash (`–`) vs em-dash (`—`) across Compare/Club/Nation.
- [ ] **Profile drawer parity (`Player` / `Staff` / `Club` / `Nation`)**:
  - Unify profile header heading level (`<h2>` in `ClubProfileView.tsx:88` and `NationalProfileView.tsx:118` to match `PlayerProfileView.tsx:81`).
  - Add `Avg PA` tile to `NationalProfileView.tsx:125-142` (matching `ClubProfileView`).
  - Add `C` captain badge to `ClubProfileView.tsx:274-280` squad table (matching `NationalProfileView`).
  - Make club nation clickable in `ClubProfileView.tsx:90-95`.
  - Stop `OpenPerson` (`ClubProfileView.tsx:375`) from clearing `NavProvider` for all callers (preserve `openClub` from `NationalProfileView` and both `openClub`/`openNation` from `Squad`).
  - Preserve scroll position & focus when drilling down from `ClubProfileView`/`NationalProfileView` (like `WithPlaceProfile` does with `hidden`), scroll `.drawer` to top on drill-down, update `Drawer` `aria-label`, and have `Escape` step back before closing the whole drawer.
- [ ] **Shortlists parity**:
  - Align sidebar counts (`Shortlists.tsx:283, 346`) with global `gender` filter (or clearly label total vs filtered), and show the friendly empty state when `"All shortlisted"` has 0 people (`Shortlists.tsx:69`).
  - Bring sidebar inline rename (`ListsPanel`, `Shortlists.tsx:288-309`) to parity with `ListTitle` (select-all on focus, blur commit/cancel, cancel button, `aria-invalid`, and mutually exclusive with delete).
- [ ] **Error cards, loading states & Retry actions**:
  - Add a **Retry** button on list (`Players`, `Staff`, `Clubs`), profile (`OpenPlayer`, `OpenStaff`, `OpenClub`, `OpenNation`, `OpenPerson`), `CompareSheet`, `PhotosCard`, and `Summary` error cards.
  - Hide the empty `<table>` and `<Pager>` (`0–0 of 0`) when a list screen is in `"error"` state (and hide/disable `Pager` during initial skeleton load, plus disable `SelectAllBox` when `rows.length === 0` and `"Go to"` when `pages <= 1`).
  - Show `App log` path in `Summary.tsx:48-69` `"No scan yet"` empty state as well.
  - Surface `sl.error` when row `Star` toggles fail on `Players`/`Staff`.
  - Allow dismissing `SelectionBar` `sel.notice` without hiding `list-tools` for 5 seconds (`Players.tsx:626`, `Staff.tsx:552`).

### B4. Stale Copy, Pronouns, Grammar & Dead TSX Code
- [ ] **Welcome screen during initial scan** (`app/src/components/StartScreen.tsx`): Don't show `"The data stays usable meanwhile."` alongside `"There is no game data yet"`, improve disabled primary button contrast, and avoid showing a green checkmark on `"Opening the database"` when `summaryFailed` is true (`app/src/lib/startup.ts:44`).
- [ ] **Neutralize pronouns & fix Forecast tooltip** (`app/src/lib/atPa.ts:49`, `app/src/components/PlayerProfileView.tsx:379, 419, 424`, `app/src/components/CompareSheet.tsx:170`): Replace hardcoded `"he"`/`"his"` and make `projectedTitle()` + `aria-label` distinguish **3-year Forecast** vs **PA** mode.
- [ ] **Fix pluralization & tooltips**:
  - `"1 club"` / `"1 club matches"` (`Clubs.tsx:435`) and `"1 player matches"` (`Players.tsx:593`).
  - Only show `(S)` in `Star` tooltip when `hotkey` is actually enabled (`Star.tsx:58`, `lib/shortlist.ts:62, 69`).
  - Replace `"filter sheet"` with `"Filters"` (`FilterChips.tsx:38`), and disable click-to-edit on non-panel chips (`club_uid`, `realistic_for`, `value_max_or_null`, `wage_max_or_null`).
  - Clarify Shortlists empty hint to mention right-clicking ★ for non-default lists (`Shortlists.tsx:131`).
  - Match Database copy `"Update from the game"` (`Summary.tsx:58-59`), add disabled `title` on `"Update from the game"` (`Summary.tsx:53, 80`), and clarify `"History rows"` (`Summary.tsx:115`).
  - Format raw integers with `formatNumber()` in `SelectionBar.tsx:148, 158, 296`, `Star.tsx:128`, and `Clubs.tsx:75`.
  - Make `SearchBar` placeholder & footer examples context-aware (`SearchBar.tsx:288, 403, 607`), record `seeAllStaff`/`seeAllClubs` in search history (`186-193`), and align `See all` threshold.
  - Mention right-click in `TableHead.tsx:83` tooltip, add `aria-pressed` + clearer tooltip to Row Density toggle, and show non-zero progress during Step 1 in `lib/scanBar.ts:53`.
  - Remove unreachable dead `Gender` filter branch in `FilterPanel.tsx:260, 558-576` & `lib/panel.ts:21, 33`.

---

## Batch C — Popups, Keyboard Navigation & Accessibility

### C1. Popups, Context Menus & Overlay Filter Panel
- [ ] **Add vertical scroll cap to `.ctx-menu`** (`app/src/styles/tables.css:551-564`): Add `max-height` + `overflow-y: auto` so 15+ shortlists in `Star.ListMenu` / `SelectionBar.TargetMenu` don't clip off-screen.
- [ ] **Improve `Popover` positioning, outside-click & focus return** (`app/src/components/Popover.tsx:26-34`, `tables.css:120-138`): Portal or viewport-clamp `ColumnsMenu` / `ViewsMenu` so they don't clip inside narrow/short containers; use capture-phase `mousedown`; restore focus to trigger on `Escape`; focus first control on open in `ViewsMenu`.
- [ ] **Fix `ContextMenu` / `HeaderMenu` / `Star` / `SelectionBar` keyboard & ARIA**:
  - `ContextMenu.tsx:19-52`: Support `ArrowUp`/`ArrowDown`/`Home`/`End` and focus restoration to trigger on close.
  - `SelectionBar.tsx:128, 172, 176, 286, 294, 299-301`: Focus `first` ref on open; wrap Confirm + Cancel buttons inside `role="alertdialog"`; add `aria-expanded` on `Add to…`/`Move to…`; add `role="menuitem"` / `role="separator"` (also in `Star.tsx:132-134, 169`).
  - `Star.tsx:95-100`, `SelectionBar.tsx:280-285`: Make `Escape` in inline `"New list…"` input cancel just the input instead of closing the whole menu.
  - `HeaderMenu.tsx:34, 75-83`: Switch container role when rendering `<ColumnPicker>` (`role="dialog"` instead of `role="menu"`), and have `Escape` in search return to the menu.
  - `Star.tsx:35-42`: Don't fire `S` shortcut behind open modals (`SettingsDialog` / `ContextMenu`).
- [ ] **Make overlay `FilterPanel` (`<= 1100px`) dismissible** (`app/src/styles/navigation.css:921-935`): Add backdrop scrim, outside-click dismiss, and `Escape` handler.

### C2. ARIA, Comboboxes, Radiogroups & Focus Rings
- [ ] **Fix `NationalProfileView` invalid `role="tabpanel"` on `<table>`** (`app/src/components/NationalProfileView.tsx:215, 238-240, 291-293`): Wrap table/empty state in a `<div id="nat-panel" role="tabpanel">` (matching `ClubProfileView.tsx:246`).
- [ ] **Add Left/Right arrow navigation & roving `tabIndex` to all `role="radiogroup"` controls**: `SettingsDialog.tsx:67-120`, `PlayerProfileView.tsx:379-393, 419-441`, `StaffProfileView.tsx:44-51`, `StaffJobsCard.tsx:101-120`, `FilterPanel.tsx:496-508, 714-775, 921-965`.
- [ ] **Fix `SearchBar` & `Suggest` combobox A11y & scrolling**:
  - `SearchBar.tsx:287-290, 341, 409`, `FilterPanel.tsx:435-436`, `Suggest.tsx:53-68`: Add `aria-autocomplete="list"`, `aria-controls`, `aria-activedescendant`, option `id`s, and `scrollIntoView({ block: "nearest" })` on ArrowUp/ArrowDown; stop `Escape` propagation & reset `active` in `Suggest`; keep non-option buttons outside `role="listbox"` in `SearchBar`.
- [ ] **Fix broken & clipped keyboard focus rings**:
  - `app/src/styles/base.css:257-263`: Exclude `input[type="checkbox"]` from `input:focus { outline: none }` so checkboxes keep crisp `:focus-visible` outlines.
  - Avoid clipping `:focus-visible` outlines inside `overflow: hidden` containers (`.seg`, `.squad-switch`, `.squad-contract-win`, `.fchip`).
  - Strengthen `:focus-visible` on `.dd-option`, `.view-name`, `.ctx-item`, `.pick-row` (currently `outline: none` + faint `var(--accent-soft)` tint) and distinguish `.tp-sw.on` from `:focus-visible` (`base.css:575-579`).
- [ ] **Minor ARIA hygiene**:
  - `StartScreen.tsx:100-105`: Use `role="dialog" aria-modal="true"` + focus trap for interactive Welcome screen (not `role="status"`).
  - `NoteBox.tsx:79-96`: Avoid rendering an unlabelled empty `<button disabled>{null}</button>` while loading.
  - `TopBar.tsx:83, 94-105`: Fix `progressbar` indeterminate ARIA and avoid duplicating `role="alert"` on scan failure.
  - `Dropdown.tsx:81, 86-91`: Avoid duplicate screen-reader label, add `aria-controls`, and handle `ArrowUp`/`Escape` from trigger.
  - `TableHead.tsx:90, 95-111`: Add `aria-valuemin`/`max`/`now` on `.col-resize`, handle multi-sort `aria-sort` cleanly; add `aria-describedby` / inline message for `BoundBox` validation errors (`FilterPanel.tsx:342`); remove `aria-live="polite"` on hover-updated `.tp-badge` (`ThemePicker.tsx:94`); add explicit `type="button"` on non-submit buttons across components.

---

## Batch D — CSS Design System, Theme Contrast & Responsive Layout

### D1. CSS Bugs, Missing Tokens & Dead-Rule Cleanup
- [ ] **Fix unstyled `.badge` usages**: Add pill variant styling to Captain `C` (`NationalProfileView.tsx:325`) and `Preferred` (`StaffJobsCard.tsx:140`, `profile.css:213-217`).
- [ ] **Resolve `.ctx-note` cross-file selector collision**: Scope or rename `.ctx-note` in `shortlists-compare.css:115-120` vs `tables.css:613-618`.
- [ ] **Fix Squad Analysis `@media (max-width: 1360px)` specificity bug** (`app/src/styles/squad-analysis.css:46-56`): Match `.sa-top-grid[data-cols="2"]` specificity inside the media query so the 2-column grid properly collapses.
- [ ] **Resolve `.squad-club-strip` duplicate override** (`app/src/styles/squad.css:159-179, 509-522`) and merge split duplicate selectors (`.squad-role`, `.squad-table td`, `.squad-options-table .squad-who`, `.sa-profile-card`, `.filter-panel .suggest`, `.attr-group li`).
- [ ] **Add missing tokens (`--info-bg`, `--mono`) & clean up unused tokens/rules**:
  - Define `--info-bg` across all 10 palettes in `tokens.css` (fixes `.sa-sev-pill[data-severity="low"]` at `squad-analysis.css:799-802` using `--accent-soft` in Chalk/Pitch/Turf, and replaces ad-hoc `color-mix` calls).
  - Define `--mono` in `tokens.css` and replace hardcoded `"Cascadia Mono", Consolas, monospace` (`base.css:627`, `tables.css:1485`, `navigation.css:1175`, `squad.css:1070`).
  - Remove unused `--sidebar` token (`tokens.css:280`) and ~230 lines of dead CSS across `squad-analysis.css`, `tables.css`, `squad.css`, `base.css`, `navigation.css`, `profile.css`, `shortlists-compare.css` (including dead `<select>` rules).

### D2. Design-System Unification
- [ ] **Unify segmented controls (`.seg` vs `.squad-switch`)**: Add missing `.seg button:hover` / `:disabled` states (`tables.css:1605-1630`) or consolidate `.seg` and `.squad-switch` into a single shared segmented-control style.
- [ ] **Unify destructive & inline-error styling**:
  - Use `.btn.bad` (`base.css:156-160`) consistently for destructive confirmations (`ViewsMenu.tsx:49`, `Shortlists.tsx:319`, `SelectionBar.tsx:139`).
  - Consolidate `.field-error` / `.sel-problem` / `.note-problem` / `.sl-problem` / `.sl-title-problem` into one shared inline-error style.
  - Fix `BetterOptions.tsx:296, 301` alerts using amber `.squad-note` instead of red `.field-error`.
  - Replace `<p className="badge warn">` on full warning sentences (`PhotosCard.tsx:55, 85`, `Summary.tsx:130`) with a proper alert/note class.
- [ ] **Standardize typography units & native input polish**:
  - Convert `squad-analysis.css`'s 36 hardcoded `px` font sizes to `rem` (matching all other stylesheets).
  - Style `.staff-cap-edit input` (`squad.css:1031-1040`, sole `<input type="number">`) with `--border-strong`, slightly wider width, and clean spinner handling; reset `padding: 0` on `ColumnsMenu` checkboxes.

### D3. Theme & Contrast Fixes (All 10 Palettes)
- [ ] **Fix invisible hover on 4 light themes** (`light`, `turf`, `paper`, and near-invisible in `mist`/`sand`): Switch `.sa-formations-table tbody tr:hover td` (`squad-analysis.css:253-255`) and `.sa-player-chip:hover` (`squad-analysis.css:845-848`) from `var(--raised)` (which equals `var(--surface)` `#ffffff` in light themes) to `var(--accent-soft)` or `var(--sunken)`.
- [ ] **Improve rating-scale & state contrast**:
  - Address `.attr-val.top` (`profile.css:444-447`) dropping below 3:1 on Sand (`2.79`), Mist (`2.87`), and Turf (`2.97`).
  - Address `.attr-val.uncertain` (`profile.css:437-441`, `opacity: 0.6`) dropping to `1.94–2.59` across all 10 themes (use a dashed underline / subtle badge or higher opacity instead of 0.6).
  - Raise `.filter-panel input::placeholder` contrast (`base.css:224-226`) above 3:1 on light themes (currently `2.75–2.90`).
  - Use `--border-strong` instead of `--border` (`1.23:1` on Void) on interactive controls like `.staff-cap-edit input` and `.squad-toggle`.
  - *(Note: full dark/light split for `--v1`–`--v5` is also tracked in `docs/backlog.md` §2.)*

### D4. Responsive & Viewport Layout Polish (`1280px` → `2560px`)
- [ ] **Fix Shortlists double-sidebar crush (`1101px–1440px`) & overlay collision (`<= 1100px`)** (`shortlists-compare.css:207-212`, `lib/panelWidth.ts:7, 15-18`, `navigation.css:921-935`): Account for `.sl-lists` (`260px`) in `OVERLAY_BELOW` and `clampPanelWidth`, and collapse `.sl-lists` on narrower screens so it doesn't crush the table or get buried by the fixed filter panel.
- [ ] **Fix Squad 3-column overflow on `1220px–1431px` laptops** (`app/src/styles/squad.css:300-302, 333, 359-363`): Adjust breakpoint or scale `.squad-pitch-wrap` max-width so pitch + depth + targets fit without horizontal overflow before stacking.
- [ ] **Fix Squad Analysis formations table horizontal clipping (`1361px–1520px`)** (`app/src/styles/squad-analysis.css:39-44`): Add `overflow-x: auto` to `.sa-formations-scroll`.
- [ ] **Tighten Compare drawer narrow columns (`4–5` players)** (`app/src/styles/shortlists-compare.css:730, 780-782`): Add `overflow: hidden; text-overflow: ellipsis;` on `.cmp-role` and reduce `.cmp-person` horizontal padding when comparing 4–5 people.
- [ ] **Ultrawide (`2560px`) polish**: Align `.squad-head` / `.squad-club-strip` max-width with the wide Squad body, and allow `.drawer` (`tables.css:1390`) to widen to `min(780px, 94vw)` so `PlayerProfileView`'s 3 attribute groups (`Technical`, `Mental`, `Physical`) sit in 3 columns on wide viewports instead of wrapping `Physical` to a second row.
