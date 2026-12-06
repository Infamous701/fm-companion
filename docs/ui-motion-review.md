# UI Design, CSS Consistency & Motion Review

Last updated: 2026-12-06  
Scope: Full-app review of all 8 stylesheets (`app/src/styles/*.css`, 10,213 lines total) and all interactive React components/views (`app/src/components/`, `app/src/views/`), following up on `docs/ui-audit.md` (Batches A–D completed 2026-12-01).

---

## 1. Executive Summary

The app's visual foundation is strong:
- **Zero hardcoded colors** outside `tokens.css` across all 10 palettes (enforced by `themeCss.test.ts`).
- **Clean inline-style discipline** (only dynamic coordinates, bar widths, and CSS custom properties).
- **Global `prefers-reduced-motion: reduce` guard** already in `base.css`.

The remaining friction comes from organic growth across milestones:
1. **No shared motion system:** `squad.css` (1,182 lines) and `profile.css` (519 lines) have **zero** transitions/animations; overlays (drawers, modals, popovers, dropdowns) snap away on close; accordions and segmented switches jump abruptly.
2. **Design token & primitive drift:** `--radius` is only used 3 times while 12 raw pixel radii and 25+ raw font sizes are scattered across the stylesheets; segmented switches and modals are duplicated with slightly different styles and keyboard behavior; `.badge.info` and `.badge.neutral` are defined twice in `base.css`.
3. **Z-index and stylesheet sprawl:** 19 raw `z-index` values (`1`–`201`) with no layering tokens; `tables.css` (2,930 lines) holds unrelated global overlays (modals, drawers, start screen, popovers, context menus, `.seg`, `.pos-picker`).

---

## 2. Motion & Micro-Animation Plan

### Guiding Principles for FM Companion
- **Fast & interruptible:** 100–160ms for micro-interactions, 180–220ms for overlays/drawers.
- **GPU-composited only:** animate `transform` and `opacity` (plus CSS `grid-template-rows` for accordions and `width` on lightweight bars).
- **Never slow down power-user loops:** do **not** animate `↑`/`↓` keyboard profile stepping in `Drawer.tsx` or large table page flips.
- **Respect accessibility:** keep the global `@media (prefers-reduced-motion: reduce)` rule in `base.css` and skip exit-animation delays in JS when reduced motion is enabled.

### Tier 1 — Foundation & High-Visibility Overlays

| # | Area | Current Behavior | Recommended Change | Files |
|---|---|---|---|---|
| **M1** | **Motion tokens** | Ad-hoc durations (`0.05s`–`0.35s`) and generic `ease-out`; `.qf` uses `transition: all 0.15s`. | Add `--dur-fast: 110ms`, `--dur-med: 180ms`, `--dur-slow: 240ms`, `--ease-out: cubic-bezier(0.16, 1, 0.3, 1)`, `--ease-in: cubic-bezier(0.4, 0, 1, 1)` to `tokens.css`. Replace `transition: all` on `.qf` with explicit properties. | `styles/tokens.css`, `styles/tables.css` |
| **M2** | **Modals & Drawers (enter + exit)** | `.modal` only opacity-fades in; `.drawer` slides in; both vanish in 1 frame on close. | Add a small `useAnimatedUnmount` hook (zero delay under reduced motion). Give `.modal` a subtle `scale(0.97) translateY(6px)` entrance and `120ms` fade+scale-down exit. Give `.drawer` a `150ms` slide-out (`translateX(28px)` + fade) on close, and a smooth cross-fade on Full-Page toggle. | `components/Drawer.tsx`, `components/SettingsDialog.tsx`, `components/CloseConfirm.tsx`, `styles/tables.css` |
| **M3** | **Popovers, Dropdowns & Menus** | `.popover` & `.ctx-menu` use `rise`; `.dd-menu` and `.search-drop` appear abruptly; menu items snap on hover. | Unified `120ms` origin-aware pop (`opacity: 0; transform: translateY(-4px) scale(0.985)` → `1`) across `.popover`, `.dd-menu`, `.search-drop`, and `.ctx-menu`. Add `90ms` `background-color` transitions on `.ctx-item`, `.pick-row`, and search hit rows. | `styles/tables.css`, `styles/navigation.css` |
| **M4** | **Floating Compare Tray & Selection Bar** | `.squad-tray-wrap .cmp-tray` and `SelectionBar` pop in/out abruptly. | Slide + fade up (`translateY(12px)`, `180ms`) when the first person is added to the tray; subtle pop on added pills; soft reveal on `SelectionBar` when rows are selected. | `styles/squad.css`, `styles/shortlists-compare.css` |

### Tier 2 — Screen-Specific Tactile Polish

| # | Area | Current Behavior | Recommended Change | Files |
|---|---|---|---|---|
| **M5** | **Squad Pitch & Panels** | `squad.css` has **0** transitions; pitch tokens, switches, and panel tabs snap instantly. | Smooth `transform` + `box-shadow` + `border-color` (`140ms`) on `.squad-token` hover (`scale(1.05)`) and active selection ring. Smooth `background-color` + `color` (`130ms`) on `.squad-switch` / `.squad-contract-win`. Subtle `140ms` fade+micro-rise on Players / Staff / Analysis and Depth / Transfer Targets tab switches. | `styles/squad.css`, `views/Squad.tsx` |
| **M6** | **Player & Staff Profiles** | `profile.css` has **0** transitions; `CA \| Forecast \| PA` jumps instantly; `CopyButton` swaps icons silently; `.star` has press scale only. | Smooth `150ms` color/opacity transition on `.attr-val` and `width` transition on rating/role/progress bars (`Rating.tsx`, `RolesCard.tsx`, `StaffJobsCard.tsx`, `VsLeagueView.tsx`, `SquadAnalysis.tsx`). Add `scale(0.85)` → `1` pop + `--ok` tint on `CopyButton` copied state. Add subtle spring pop (`1` → `1.22` → `1`, `220ms`) when `.star.on` activates. | `styles/profile.css`, `styles/shortlists-compare.css`, `components/CopyButton.tsx` |
| **M7** | **Filter Panel Accordions & Chips** | Chevron rotates (`0.15s`), but `.fp-section` body snaps open/closed; `.fchip` uses `rise` only. | Animate `.fp-section` body with CSS `grid-template-rows: 0fr` → `1fr` (`180ms var(--ease-out)`) for silky zero-JS expand/collapse. Give `.fchip` a `scale(0.94)` + fade pop (`140ms`) and hover transitions on its `×` button. | `components/FilterPanel.tsx`, `styles/navigation.css`, `styles/tables.css` |

### Tier 3 — Subtle Craft Details

| # | Area | Current Behavior | Recommended Change | Files |
|---|---|---|---|---|
| **M8** | **TopNav Active Indicator & View Fade** | Nav tabs switch color abruptly; view swaps are hard cuts. | Smooth tab color/background transitions + optional sliding bottom indicator under the active tab; subtle `140ms` fade-in on `.players-view:not([hidden])`. | `components/TopBar.tsx`, `styles/navigation.css` |
| **M9** | **Table Row Links & Hover** | `.row-link` underline/color and table row highlights snap instantly. | Add `transition: color var(--dur-fast), text-decoration-color var(--dur-fast)` on `.row-link` and `90ms` `background-color` transition on `table.list tbody tr` and `.squad-table tbody tr`. | `styles/tables.css`, `styles/squad.css` |
| **M10** | **Banners & Theme Switching** | `.banner` appears abruptly; switching palettes in Settings is a hard flash. | Slide-down entrance on `.banner`. Add a temporary `.theme-switching` class for `180ms` when changing palette in Settings so background/surface/text colors cross-fade smoothly without adding transition overhead during normal use. | `App.tsx`, `lib/theme.ts`, `styles/base.css` |

---

## 3. UI Design, Component & CSS Consistency Review

### Priority A — Component & Primitive Unification

1. **Unify Segmented Switches (`.seg` vs. `.squad-switch` vs. `.squad-contract-win`)**
   - **Finding:** `SettingsDialog`, `CompareSheet`, `FilterPanel`, `PlayerProfileView`, `ProgressView`, and `VsLeagueView` use `.seg` (`tables.css:2809`) with `.on` + `role="radiogroup"` + `radioGroupKeyDown`. Meanwhile, `Squad.tsx` and `BetterOptions.tsx` use `.squad-switch` (`squad.css:86`) with `[aria-pressed]`/`[aria-selected]`, different border-radius (`6px`), no transitions, and no arrow-key radiogroup support.
   - **Recommendation:** Extract a small shared `<SegmentedSwitch>` component (or unify `.squad-switch` onto `.seg` with consistent radius, padding, transitions, focus ring, and arrow-key navigation).

2. **Extract a Shared `<Modal>` Wrapper (`SettingsDialog.tsx` + `CloseConfirm.tsx`)**
   - **Finding:** Both dialogs duplicate `.modal-backdrop`, `.modal`, `useFocusTrap`, and `Escape` key handling (`SettingsDialog.tsx:53`, `CloseConfirm.tsx:91`).
   - **Recommendation:** Extract `<Modal>` handling portal/backdrop, focus trap, Escape-to-close, and unified enter/exit animations (M2). `CloseConfirm` only needs a `size="sm"` prop and elevated `z-index` token.

3. **Deduplicate `.badge` & Consolidate Pill/Tag Variants**
   - **Finding:** `.badge.info` and `.badge.neutral` are defined **twice** in `base.css` (lines `791–800` and `1146–1155`) with conflicting definitions (the second block silently overrides the first). Across the app, pills/tags exist under 8+ separate classes (`.badge`, `.qf`, `.fchip`, `.chip-btn`, `.trait-pill`, `.prof-delta-pill`, `.fp-badge`, `.squad-shape`, `.squad-badge-future`).
   - **Recommendation:** Remove the duplicate `.badge` definitions in `base.css` and standardize badge height, padding, font-size, and radius (`--radius-pill`) across status badges, count badges, and tags.

### Priority B — Design Token Standardization (`tokens.css`)

4. **Border-Radius Scale (12 raw values → 5 tokens)**
   - **Finding:** `--radius: 8px` is defined in `tokens.css:274` but only used **3 times**, while 170+ declarations use raw `1px`, `2px`, `3px`, `4px`, `5px`, `6px`, `7px`, `8px`, `10px`, `12px`, `20px`, `999px`.
   - **Recommendation:** Introduce a compact scale in `tokens.css`:
     - `--radius-xs: 4px` (attribute chips, kbd hints, small tags)
     - `--radius-sm: 6px` (inputs, compact buttons, menu rows, segmented switches)
     - `--radius-md: 8px` (standard buttons, pitch, dropdowns)
     - `--radius-lg: 12px` (cards, modals, popovers)
     - `--radius-pill: 999px` (pills, quick filters, filter chips, badges)

5. **Typography Scale (25+ raw sizes → 6 tokens)**
   - **Finding:** `font-size` spans 25+ micro-variations (`0.67rem`, `0.7rem`, `0.72rem`, `0.73rem`, `0.74rem`, `0.75rem`, `0.76rem`, `0.78rem`, `0.8rem`, `0.82rem`, `0.84rem`, `0.85rem`, `0.86rem`, `0.87rem`, `0.88rem`, `0.9rem`, `0.92rem`, `0.95rem`, `1rem`, plus hardcoded `10px` and `11px`).
   - **Recommendation:** Define a 6-step scale in `tokens.css` (`--text-xs: 0.72rem`, `--text-sm: 0.8rem`, `--text-md: 0.86rem`, `--text-base: 0.94rem`, `--text-lg: 1.05rem`, `--text-xl: 1.3rem`) and migrate new/touched components onto it progressively.

6. **Formalize Z-Index Layering Tokens**
   - **Finding:** 19 raw `z-index` values (`1`–`201`) are scattered across 7 files:
     - `40` is used simultaneously by `.drawer-backdrop`, `navigation.css:902`, and `navigation.css:1244`.
     - `.drop-line` (`navigation.css:1673`) sits at `150`, higher than `.modal` (`70`/`71`) and `.start` (`100`).
     - `.close-confirm` sits at `200`/`201`.
   - **Recommendation:** Define semantic stacking tokens in `tokens.css`:
     - `--z-sticky: 5` (sticky table headers/cells)
     - `--z-topbar: 20`
     - `--z-popover: 30` (dropdowns, popovers, search dropdown)
     - `--z-tray: 35` (floating compare tray)
     - `--z-drawer: 40` (backdrop `40`, panel `41`)
     - `--z-menu: 60` (context menus above drawers)
     - `--z-modal: 70` (settings dialog `70`/`71`)
     - `--z-start: 100` (start screen)
     - `--z-confirm: 200` (close confirmation `200`/`201`)

7. **Interaction & Focus Micro-Consistency**
   - **Disabled cursor:** `.btn:disabled` uses `cursor: default` (`base.css:162`), while `.squad-switch button:disabled` uses `cursor: not-allowed` (`squad.css:115`). Standardize on `cursor: default` (desktop convention) or `not-allowed` everywhere.
   - **Focus rings:** Global `:focus-visible` uses `outline: 2px solid var(--accent); outline-offset: 2px; border-radius: 4px;` (`tokens.css:314`), while some controls override with `outline-offset: -2px` or `box-shadow: inset ...`. Keep inset focus rings only for clipped overflow containers (segmented switches, menu rows) and verify every interactive element inherits cleanly.
   - **Cleanup `!important`:** `squad.css:72` (`margin-top: 10px !important`) can be removed by increasing selector specificity (`.squad-notactic .squad-notactic-action`).

### Priority C — Structural Cleanup & Deferred Polish

8. **Split `tables.css` (2,930 lines)**
   - **Finding:** `tables.css` currently bundles tables, quick filters, filter chips, popovers, context menus, start screen, settings modal, drawers, segmented switches, position picker, and close-confirm dialog.
   - **Recommendation:** Extract two focused stylesheets:
     - `styles/overlays.css` — `.drawer`, `.modal`, `.close-confirm`, `.popover`, `.ctx-menu`, `.start`.
     - `styles/controls.css` — `.seg`, `.qf`, `.fchip`, `.chip-btn`, `.pos-picker`.
   - Keeps `tables.css` focused on data tables and toolbars and makes styling changes far safer.

9. **Separate Dark & Light Rating-Scale Palettes (`--v1`–`--v5`)** *(already tracked in `docs/backlog.md`)*
   - Brighten dark-theme `--v5` so luminance rises monotonically 1→20, and deepen light-theme `--v1`–`--v5` so all 5 bands clear WCAG AA 4.5:1 (updating `app/src/lib/themeCss.test.ts` accordingly).

---

## 4. Recommended Implementation Order (Batched)

To ship smoothly without a risky mega-PR, this work splits cleanly into **3 focused batches**:

1. **Batch 1 — Tokens, Primitive Cleanup & Overlay Motion** *(done 2026-12-06)*
   - Add motion, radius, and z-index tokens to `tokens.css`.
   - Remove duplicate `.badge` rules in `base.css`; fix `.qf` `transition: all`; fix `squad.css` `!important`.
   - Extract `<Modal>` + `useAnimatedUnmount`; add smooth enter + exit animations to `Drawer`, `SettingsDialog`, `CloseConfirm`, `Popover`, `Dropdown`, `ContextMenu`, `SearchBar`, `CompareTrayBar`, and `SelectionBar` (M1–M4).
2. **Batch 2 — Unified Switches & Tactile Screen Motion** *(done 2026-12-06)*
   - Unify `.squad-switch` with `.seg` (visual + keyboard radiogroup consistency).
   - Add Squad pitch token hover/selection transitions, panel/tab transitions, Profile `CA | Forecast | PA` & bar transitions, `CopyButton` pop, `Star` spring pop, and CSS-grid `FilterPanel` accordions (M5–M7).
3. **Batch 3 — Craft Polish, Stylesheet Split & Rating-Scale Palettes** *(done 2026-12-06)*
   - TopNav active indicator, table row/link hover polish, banner slide-down, and `.theme-switching` cross-fade (M8–M10).
   - Split `tables.css` into `overlays.css`, `profile-tabs.css`, and `controls.css`, added `--text-*` scale tokens in `tokens.css`, and swept legacy stylesheets onto `--radius-*` (118 declarations) and `--text-*` (238 declarations).
   - Split `--v1`–`--v5` into separate shared dark (monotonic luminance) and light (WCAG AA 4.5:1) rating-scale palettes in `tokens.css`, enforced by `themeCss.test.ts`.

Each batch should be verified with `npm test`, `npm run build`, and live Windows UI screenshots via the `windows-ui-check` workflow.
