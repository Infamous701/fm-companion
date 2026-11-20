# Squad step 4: better options — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline). Steps use checkbox (`- [ ]`) syntax.

**Goal:** For the slot picked on the Squad screen, list players at other clubs (or free agents) who beat the starter,
with a **Best anywhere | Realistic** switch; the screen's CA | PA switch decides whether they are judged today or at PA.

**Spec:** `docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md` ("Better options"; the Realistic limits and
suggested values were the builder's calls there).

## Decisions (from the spec, made concrete)

- A candidate is a **player** rated **15+** at the slot's position (the Squad rule), not at the user's club, of the
  user's club's gender, whose score **in the starter's role** at that position is **above the starter's** (today's
  score in CA view, score at PA in PA view; a player with nothing to project uses today's). A slot with no starter
  lists everyone rated 15+ there. Free agents are included.
- **Best anywhere:** the top 50. **Realistic:** the same with a limit on **value** and on **weekly wage**
  (a player with no known value or wage is kept: it cannot be judged). Limits are typed in the chosen currency
  (wages in the chosen period), kept per club in local storage; with nothing stored they start at the club's
  **balance** and its **highest current wage**.
- Not built (backlog): the club-reputation gap limit; the tactic's role per slot (the starter's best role is used).
- Rows: photo, flag, name, age, club (badge), score and the gap to the starter, value, wage, contract end.

## Tasks

### 1. The store

`crates/fm-store/src/options.rs`: `OptionsQuery { position, role, above: Option<f64>, at_pa, max_value: Option<i64>,
max_wage: Option<i64>, limit: u32 }` (serde + ts-rs), `OptionRow`, `Store::squad_options(&OptionsQuery)`.
`SquadView` gains `club_top_wage: Option<i64>`.

- [ ] Failing tests (`tests/squad.rs`): better players first, own club and equal scores excluded; a free agent; value and
  wage limits (unknown kept); the club's gender; PA view uses potential; the limit; no starter; `club_top_wage`.
- [ ] Implement; `cargo test -p fm-store`. Commit.

### 2. The command and the screen

`squad_options` Tauri command (`query: OptionsQuery`), `api.squadOptions`, bindings.
`lib/squad.ts`: `limitFromText`, `limitText`, `gapLabel`, `OPTION_MODES`; `components/BetterOptions.tsx`; the side panel
gets **Depth | Better options** tabs.

- [ ] Failing tests for the helpers; implement; `npm test`, `npm run build`. Commit.

### 3. Check with real data, docs, review

- [ ] `real_db` timing of the options query on the PSG scan (target: under 100 ms); look at the screen in the app
  (built into its own target folder, since the user's dev app holds the exe).
- [ ] `CLAUDE.md`, backlog, a start-screen tip; fresh review; fix Critical and Important.
