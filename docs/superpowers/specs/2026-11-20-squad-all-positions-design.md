# Squad: every position on the pitch (A) — design

2026-11-20. Extends the Squad screen (`2026-11-19-milestone-4-squad-design.md`). Step A of two: B, a role picker, comes later.

Status: A and B are built (2026-11-20). Changes from this text as built: the unused positions are blank spots (a dashed ring with the position), not dimmed players; the panel's first tab is "Squad" for an unused position ("Depth" for a slot); the CA | PA switch moved from the header to the row of tabs; and B, the role picker, sits between the tabs and the switch ("Starter's role" for a slot, "Best role" for an unused position; a picked role ranks the club's players and the targets in that role against the club's best in it; `Store::squad_role`, `roles::roles_at`). A slot with nobody rated 15+ also lists role-less targets.

## What the user asked

All the positions on the pitch, so the user can click any one and see the best players in the team and the transfer targets
there. Agreed in conversation: all 14 positions always shown, the unused ones dimmed; the lists sit beside the pitch as
they do now (no new view); A first (each player scored in his single best role at the position), B later (a role picker,
for used and unused positions).

## Behaviour

- The pitch draws every position the game has (GK, DL, DC, DR, WBL, WBR, DM, ML, MC, MR, AML, AMC, AMR, ST). A position
  the tactic uses keeps its token (starter, score, cover ring) exactly as today. A position it does not use is a dim spot
  with its position label; it is clickable and keyboard-focusable like a token, and says "Not in your formation" in its
  tooltip.
- Picking a spot (used or not) fills the side panel, whose tabs stay **Depth | Transfer targets**.
- **Used position:** unchanged (the slot's starter and role; depth; targets above the starter's score in his role).
- **Unused position ("Squad here" in place of Depth):** everyone at the club rated 15+ there (first team, youth and B team;
  youth and B team dimmed as in Depth), ranked by the player's best role score at the position, best first, with that role
  shown on the row and a "Starts at <position>" tag for anyone in the XI. No cover verdict (that belongs to the formation's
  slots). Judged on the CA | PA view like everything else.
- **Transfer targets at an unused position:** the same top 10, Best available or Realistic, but each candidate is scored in
  his own best role at the position, and the bar is the best such score among the user's players there (no bar, so
  everyone rated 15+, when the club has nobody). Each row shows its role. Same limits, same filters (other clubs and free
  agents, the club's gender).
- Two slots at one position still share one list (unchanged).

## Rules and edges

- A position is the same string the pitch uses (`squad_position`: SW is DC).
- "Best role" is the highest `player_role.score` (or `score_at_pa`, else `score`, in the PA view) over the roles listed at
  that position, per player.
- A used position's data does not change; this adds a second kind of pick.
- No usable tactic: the screen still has no pitch (unchanged), so there is nothing to click.
- Tie-breaks as everywhere: score descending, then person id.

## Store

- `Store::squad_position(position, at_pa) -> PositionView { position, in_formation, rows: Vec<DepthEntry> }`: the club's
  players rated 15+ at the position, one row each at his best role, with `starts_at` set for the XI. Built in the same pass
  as `squad` so the XI is the one on screen.
- `OptionsQuery.role` becomes optional: `None` means "each candidate's best role at the position", and the response row
  carries the role it was scored in (`OptionRow.role`). The existing query with a role is unchanged.
- Timing: the best-role form groups `player_role` by player for one position; measure on the real database (target well
  under 100 ms, like the existing options query) before the UI uses it.

## UI

- `SquadPitch` gets the full position grid (positions from `lib/pitch.ts`); unused spots use a `squad-spot-dim` style
  from the existing tokens (no new colours). `Squad.tsx` holds the picked position (not slot index) so a click on an unused
  spot is possible; the used slots keep their index.
- `DepthPanel` gets a variant for an unused position (title "Squad here", Role column, no cover line).
- `BetterOptions` takes the starter's role, or none; with none its hint explains "scored in his best role".
- Tip: "On the Squad screen, click any position on the pitch, even one your formation does not use, to see your best players
  there and who you could sign." (replaces nothing; `squad-options` stays).

## Not in this step

- The role picker (B), for used and unused positions.
- Cover verdicts or future cover for unused positions.
- Staff tab.

## Tests and checks

- Store: best role per player (a player with two roles at the position ranks on the higher one), XI tag, youth dimmed
  flag, empty position, PA view, `role: None` options (bar from the club's best, no bar, limits, other club excluded),
  timing on the real database.
- UI: the position grid (14 spots, used ones carry the starter), the pick state, the panel variants, helpers.
- In the app: click a used and an unused position in CA and PA, Realistic limits.
