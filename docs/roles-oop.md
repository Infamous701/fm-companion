# Out-of-possession roles: evidence (parked 2026-11-15)

No scoring rule holds on a second club, so these roles are not shown in the app. Data and scripts:
`research/roles/`. Moved here from `docs/backlog.md` on 2026-12-08.

- **Data we have:** 39 roles in `roles/fm27.json`, all read from FM27 profile screenshots (Liverpool save, 2026-11-14):
  key (pink) and preferable (violet) attributes, and the role list the game shows at each position. The FM26 article's
  28 roles had only 2-3 key attributes each; FM27 shows more, and ten roles the article lacked (Goalkeeper,
  Centre-Back, Wide Centre-Back, Full-Back, Wing-Back, Defensive Midfielder, Central Midfielder, Wide Midfielder,
  Attacking Midfielder, Centre Forward). Role counts per position: GK 3, DC 6, DR 3, WBR 3, DM 5, MC 4, MR 3, AMC 4,
  AML 4, ST 4. The mirrored sides (DL, WBL, ML, AMR) list the same roles: checked in the role orders below. Tools and
  raw readings: `research/roles/` (`capture-role.ps1`, `oop-highlights.txt`, `apply-oop.js`).
- **Role orders (2026-11-14):** 80 lists from 33 Liverpool players, every position, in `research/roles/oop-orders.txt`
  (and `role-orders-oop.json`), with a scan taken at the same moment (`fm-oop.db`, outside the repo). The order is
  per player (Gomez at DR: Full-Back first; Araujo: Pressing Full-Back first), so it carries information.
- **What fits (`oop-fit.js`, Kendall tau against the game's order):**
  - Listing threshold: roles are shown at positions rated 12+ and not below (Ngumoha at ST, rated 10: "No suitable
    best roles for this position"). Same as in possession.
  - The in-possession formula (key 3, preferable 1, averaged) fits poorly: tau 0.51, 30 of 80 lists exact.
  - Key attributes only (averaged): tau 0.61, 28 exact, and it holds on held-out halves (0.62 / 0.61). Any weight on
    the preferable attributes makes it worse; summing instead of averaging is far worse (0.10).
  - Per-role `moves_to` destinations (greedy search, as for in possession): 0.74 on the lists fitted, but 0.62-0.64
    held out, so no real gain; several picked destinations make no sense (Winger -> AML). Not adopted.
  - Worst positions: AMC (0.03), wingers and strikers (0.33-0.40), DC (0.44); best: DM, MR, DL, WBL (0.80-1.0).
- **Second round (2026-11-15), all figures held out:**
  - Offsets per role type (`oop-prior.js`, leave one player out on Liverpool): Outlet -0.75 and Holding +0.5 took tau
    from 0.61 to 0.72; one offset per role type 0.725; one per role 0.716.
  - "Unnecessary" penalties at DC and GK (`oop-unnecessary.js`): the game does not highlight unnecessary attributes
    and the FM26 article lists none out of possession, so they were searched. Held out they made it worse (0.45 to
    0.28) and the picks made no sense (crossing on Line-Holding Goalkeeper).
  - **A second club:** 84 lists from 21 Arsenal players in the same save (10 at DC, 4 at GK), captured by Claude Code
    driving the game window, in `research/roles/oop-orders-arsenal.txt`; scan of the same moment `fm-oop2.db` and
    `raw-2026-07-14.csv`, outside the repo. Every rule fitted on Liverpool, scored on Arsenal (`oop-arsenal-test.js`):
    key average 0.52, + Outlet only 0.565, + Outlet and Holding 0.55, one offset per role type 0.57, one per role 0.47.
    Raw 0-100 attributes instead of 1-20 change nothing (0.52-0.57). DC stays 0.44, GK 0.17.
  - What holds on both clubs: the 12+ listing threshold, and Outlet roles rank lower than their key attributes say.
    The Holding bonus was a Liverpool pattern (it hurts Arsenal's full-backs).
- **Decision:** not shown in the app. About 0.55 on a club never fitted means the order would often be wrong; in
  possession reached 0.80 on a held-out club. The game uses something we do not read (perhaps a full weight table
  per role that the highlights do not show).
- **To reopen it needs** a source for the weights (like the FM26 article was for in possession), or many more lists
  (several hundred) to fit per-attribute weights. Stars stay ruled out (`docs/backlog.md`, Decided against).
- **If it is ever built:** a scoring block per phase in the roles file; `fm-store::roles` rates both (today it filters
  to the one scored phase); `PlayerRoles` per phase in the profile; a second short list on the card ("Out of
  possession: top 3").
