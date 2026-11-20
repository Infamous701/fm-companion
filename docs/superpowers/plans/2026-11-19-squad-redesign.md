# Squad screen redesign (build step 2a) — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (the user chose inline execution). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild the Squad screen as agreed on 2026-11-19: 15+ eligibility, first-team readiness with future cover,
cover that follows the number of slots per position, a drawn vertical pitch with photo tokens, a club header and card,
a richer depth list, and no list of shapes.

**Architecture:** The rules live in `fm-store::squad` (one query gains the rating, the team type, the nation and the
score at PA); the UI only draws. The club header and card reuse `api.clubProfile(club_uid).club` (`ClubRow`), the
pitch reuses the profile pitch's `.pitch` / `.pitch-lines` look, photos and badges reuse `pictureUrl`, `Badge`.

**Tech Stack:** Rust (rusqlite, serde, ts-rs), React + TypeScript, Vitest.

**Spec:** `docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md`, section "Squad screen redesign".

## Global Constraints

- Branch `claude/squad-best-xi` (continues the open branch; nothing pushed).
- Eligibility on the Squad screen: position rating **15+** (`MIN_SQUAD_RATING = 15`). `player_role` keeps 12+ rows and
  the profile keeps 12+.
- First team = the contract's team has `team_type = 0`. Only first-team players outside the XI count as cover.
- Gap: 1.0 (as before). A position used n times needs n backups within the gap for Covered.
- Future cover: a non-first-team player outside the XI whose `score_at_pa` is within the gap of the slot's starter.
- Colours only from the theme tokens (`lib/themeCss.test.ts`); icons only from `components/Icons.tsx`.
- `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings` after Rust type changes; `npm test` from PowerShell.

## Review Focus

1. A position whose only 15+ players are youth: the starter may be a youth player (the XI takes the best), cover is
   None, and the youth backups show as future cover only when their PA score is close. Test in Task 1.
2. Two slots at one position and one close backup: Thin, not Covered. Test in Task 1.
3. A player rated 12-14 at a position: absent from that position's XI, depth and cover. Test in Task 1.
4. Photos off in Settings, or no pack: tokens show initials; nothing breaks. Checked in Task 3 in the app.
5. A club with no league or nation in the data: the header shows what it has, no empty badges. Checked in Task 3.

---

### Task 1: The rules in `fm-store::squad`

**Files:** Modify `crates/fm-store/src/squad.rs`; Test `crates/fm-store/tests/squad.rs`.

**Interfaces (produces):**
- `pub const MIN_SQUAD_RATING: i64 = 15;`
- `pub fn cover(starter: f64, backups: &[f64], needed: usize) -> Cover` — `backups` are first-team players outside
  the XI at the position: `None` when empty; `Covered` when at least `needed` are within 1.0 of `starter`; else `Thin`.
- `DepthEntry` gains `nation_uid: Option<u32>`, `first_team: bool`, `score_at_pa: Option<f64>`, `future: bool`
  (future cover for this slot, as defined above).
- `SlotPick` gains `needed: usize` (slots at this position in the shape) and `future_cover: bool` (any `future` entry).

- [ ] Write failing tests: `cover` with `needed` 1 and 2; a 14-rated player is not eligible; youth not cover and
  future cover when PA close; two DC slots with one close backup is Thin; `needed` equals the count in the shape.
- [ ] Run `cargo test -p fm-store --test squad`: FAIL (compile).
- [ ] Implement: the members query joins `player_position` (rating >= 15), `team` (type), `person.nation_uid`,
  `player_role.score_at_pa`; cover and future per slot.
- [ ] Run `cargo test -p fm-store`: PASS. Commit.

### Task 2: The screen

**Files:** Modify `app/src/views/Squad.tsx`, `app/src/components/SquadPitch.tsx`, `app/src/lib/squad.ts`,
`app/src/lib/squad.test.ts`, `app/src/styles.css`, `app/src/bindings.ts` (regenerated), `app/src/lib/tips.ts`.

**Interfaces (produces, `lib/squad.ts`):**
- `export const DEPTH_SHOWN = 5;`
- `export function depthRows<T>(rows: T[], all: boolean): T[]` — the first `DEPTH_SHOWN`, or all.
- `export function coverLabel(c: Cover, needed: number): string` — "Covered", "Thin cover", "No cover"; with
  `needed > 1` the label says so: "Thin cover (2 needed)".
- `export function initials(name: string): string` — reuse from `components/Badge.tsx` if exported there, else here.

Screen: header (club badge, name, nation flag, league logo and division, reputation level word, "Best fit: <shape>");
pitch (`.pitch` look, tokens: round photo with initials under it, score badge, flag, short name, cover ring, a dot for
future cover; the selected token ringed in the accent); right column: club card (balance in the chosen currency,
training and youth facilities words, head coach, captain, first-team average age and PA) and the depth panel (photo,
flag, name, Starts / Starts at, role, score; youth and B team dimmed with a "future" tag when `future`; top 5 and
"Show all (n)"). No formation control; the store's `formation` argument stays for step 3. Remove the remembered shape,
the dropdown and the "Updating…" note (no shapes to switch). Tip: reword to the new screen.

- [ ] Write failing tests for `depthRows` and `coverLabel`; run (FAIL).
- [ ] Implement; `npm test` and `npm run build` PASS. Commit.

### Task 3: Check it in the app, docs

- [ ] Rescan a copy (the game is running) and drive the debug app over the DevTools port; screenshots in a dark and a
  light theme; check the Review Focus items 4-5.
- [ ] `CLAUDE.md` (Squad screen line), `docs/backlog.md` (step 2a built). Commit.
