// One-line tips for the start screen. Each describes something the app really does. Pure; unit-tested.
//
// Every tip has an id (kept when a tip is reworded slightly; a new id when it says something new) and the date it was
// added. The start screen shows tips the user has not seen yet first, newest first, so a new feature's tip comes up on
// the next start instead of by chance; once every tip has been seen they come round in a shuffled order.

import { t } from "../i18n";

export interface Tip {
  id: string;
  text: string;
  /** yyyy-mm-dd; on the same date, a tip further down the list counts as newer. */
  added: string;
}

/** Localized tip text for display, falling back to `tip.text`. */
export function tipText(tip: Tip): string {
  return t(`tips.${tip.id}`, { defaultValue: tip.text });
}

export const TIPS: Tip[] = [
  { id: "search-keys", added: "2026-11-16", text: "Press / or Ctrl+K to search players, staff and clubs from anywhere." },
  { id: "typed-filters", added: "2026-11-16", text: "Type filters straight into the search box, like pa 150- age -21 pos st, and press Enter." },
  { id: "heading-menu", added: "2026-11-16", text: "Right-click a column heading to add another column right after it." },
  { id: "second-sort", added: "2026-11-16", text: "Shift+click a column heading to sort by a second column." },
  { id: "views", added: "2026-11-16", text: "Save the filters, sort and columns you like together as a View." },
  { id: "paging-keys", added: "2026-11-16", text: "Press [ and ] to turn pages, and Ctrl+Home or Ctrl+End to jump to the first or last." },
  { id: "profile-arrows", added: "2026-11-16", text: "With a profile open, the ↑ and ↓ keys step through the list, across pages." },
  { id: "panel-width", added: "2026-11-16", text: "Drag the edge of the filter panel to make it wider or narrower." },
  { id: "club-teams", added: "2026-11-16", text: "Open a club to see its squad and staff, one team at a time." },
  { id: "club-on-loan", added: "2026-12-04", text: "In a club profile, press Out on loan beside the team buttons to see its players at other clubs and when they are back." },
  { id: "list-links", added: "2026-12-04", text: "In the Players, Staff and Clubs lists, click a name, club or nation to open its profile; with no profile open, ↑ and ↓ move between names and Enter opens one." },
  { id: "injuries", added: "2026-12-04", text: "A red cross beside a player's name means injured, amber means back in training but not yet fully fit; type injured, returning, !injured or out -3w (back within three weeks) in the search box, or use Out for in the Condition section of the filter panel." },
  { id: "settings-key", added: "2026-11-16", text: "Press Ctrl+, to open the settings; they open on the page you used last." },
  { id: "ask-before-closing", added: "2026-12-04", text: "The app asks before it closes, so a stray click on the X does not shut it; tick Don't ask again, or turn off Ask before closing in Settings, to close at once." },
  { id: "move-columns", added: "2026-11-16", text: "Drag a column heading to move it, and its right edge to resize it." },
  {
    id: "staff-typed-filters",
    added: "2026-11-16",
    text: "On the Staff screen, filters typed in the search box go to the Staff list, like ca 140- or col world_reputation.",
  },
  { id: "staff-my-team", added: "2026-11-16", text: "The My Team quick filter on the Staff screen lists everyone employed at your club, in all its teams." },
  { id: "pictures-off", added: "2026-11-16", text: "Player photos, club badges, logos and flags can be turned off across the app in Settings (Ctrl+,), under Appearance." },
  {
    id: "pictures-folder",
    added: "2026-11-16",
    text: "Badges, flags and photos come from your own logo and face packs; choose their graphics folder in Settings under Appearance.",
  },
  { id: "search-clubs", added: "2026-11-16", text: "Search finds staff and clubs too: pick a club to open its profile, or Shift+Enter to list its players." },
  { id: "club-link", added: "2026-11-16", text: "In a player's profile, click the club's name to open that club's profile." },
  { id: "tip-arrows", added: "2026-11-16", text: "Use the ‹ › arrows beside a tip, or the ← → keys, to read the other tips." },
  {
    id: "shortlist-star",
    added: "2026-11-17",
    text: "Click the star beside a name, or press S in a profile, to shortlist someone on your default list; right-click the star to choose another list.",
  },
  { id: "shortlist-search", added: "2026-11-17", text: "Type short in the search box to list your shortlisted players, or short:january for one list." },
  { id: "default-list", added: "2026-11-17", text: "On the Shortlists screen, pin another list to make it the default one that the star adds to." },
  { id: "shortlists-screen", added: "2026-11-17", text: "Open Shortlists in the top bar to see one list at a time, with your notes beside each name." },
  { id: "shortlist-rename", added: "2026-11-17", text: "On the Shortlists screen, click the pencil beside the list's name above the table to rename it." },
  {
    id: "shortlist-bulk",
    added: "2026-11-17",
    text: "On the Shortlists screen, tick people (the box before a name) to add, move or remove them in one go; sort by Added to see the newest first.",
  },
  { id: "compare-tray", added: "2026-11-17", text: "Press the scale button beside the star in Players, Staff, Shortlists, Squad, or any profile to add up to five people to the compare tray across searches, then press Compare." },
  { id: "compare-pa", added: "2026-11-17", text: "In a comparison of players, switch between CA, Forecast and PA to compare their attributes and roles now, in 3 years, or at their potential." },
  { id: "compare-order", added: "2026-11-17", text: "In a comparison, click a row's name (Current ability, Finishing) to put the best person first; click again for the lowest, and a third time for the original order." },
  { id: "notes", added: "2026-11-17", text: "Click “Add note” in anyone’s profile to write a note; it is saved as you type and shows as a short preview afterwards." },
  { id: "role-pick", added: "2026-11-17", text: "In a player’s Positions and roles card, his top role is highlighted by default; click another role to switch, or click it again to clear." },
  { id: "club-typed-filters", added: "2026-11-18", text: "On the Clubs screen, filters typed in the search box go to the Clubs list, like rep 8000- or col short_name." },
  { id: "nation-open", added: "2026-11-18", text: "Click the nation under a name in a profile, or search for a nation, to see its national teams’ squads and staff." },
  { id: "national-link", added: "2026-11-18", text: "In a player’s profile, click his national team to open that nation’s teams." },
  { id: "squad-best-xi", added: "2026-11-19", text: "Open Squad in the top bar to see your XI, and click a position to see who covers it." },
  { id: "squad-pa", added: "2026-11-19", text: "On the Squad screen, switch from CA to Forecast or PA to see your XI in 3 years or if every player reached his potential." },
  { id: "squad-tactic", added: "2026-12-03", text: "Change your tactic or XI in FM and press Update: the Squad screen shows it straight away, no need to save the game." },
  { id: "squad-positions", added: "2026-11-20", text: "On the Squad screen, click an empty spot on the pitch (a position your formation does not use) to see your best players there and who you could sign." },
  { id: "squad-role", added: "2026-11-20", text: "On the Squad screen, pick a role in the depth panel header to rank your players and transfer targets in that role at the position." },
  { id: "squad-on-loan", added: "2026-12-04", text: "In Squad Depth, press the On loan pill to also list your players out on loan, with the club they are at (hover the tag for when they are back)." },
  { id: "squad-target-filters", added: "2026-11-20", text: "In Transfer targets, narrow by age, Wonderkids, Contract ending (6m / 1y / 2y), Transfer listed or Loan listed, and click Age, Value, Wage or Role Rating to sort." },
  { id: "squad-options", added: "2026-11-19", text: "On the Squad screen, pick a position and open Transfer targets to see the top 15 players elsewhere who beat your starter (or your best player at a position you do not use); Realistic keeps them within your value, wage and club-reputation limits." },
  { id: "peak-forecast", added: "2026-11-21", text: "Young player profiles (under 25 with room to grow) show a realistic career Peak forecast, including how they would develop at your club's facilities." },
  { id: "staff-pa", added: "2026-11-21", text: "In a staff member's profile, switch from CA to PA in the Top jobs card to see their projected attributes and jobs if they reach their potential." },
  { id: "role-focus", added: "2026-11-21", text: "In a player's Forecast or PA view, pick a role and switch to Role focus to estimate how his headroom would concentrate into that role's key attributes." },
  { id: "player-forecast-3y", added: "2026-11-21", text: "In any player's profile, switch to Forecast to see their projected ability and attributes 3 years from now — including aging decline for veterans." },
  { id: "squad-staff", added: "2026-11-26", text: "On the Squad screen, switch to Staff to inspect Coaching, Recruitment, Medical roles and Staff Attention (vacant roles and expiring contracts), set board caps, and star targets to shortlist them." },
  { id: "staff-top-jobs", added: "2026-11-26", text: "In a staff member's Top jobs card, switch between Best Role and Preferred, and click any job to highlight its key and preferable attributes." },
  { id: "staff-job-filters", added: "2026-11-27", text: "On the Staff screen, open Job in Filters to pick a job, switch between CA and PA rating, and filter by FM willing (10+, 15+, or 20)." },
  { id: "players-role-filter", added: "2026-11-22", text: "Filter and sort the Players list by any role: pick a position on the pitch in Ability to see its roles (and switch Match roles to Any for OR), use the Columns menu, or type e.g. role ap 17 in the search box." },
  { id: "app-updates", added: "2026-12-09", text: "The app looks for a new version when it starts and offers it in a banner; check by hand, or turn that off, in Settings (Ctrl+,) under Help & About." },
  { id: "report-bug", added: "2026-12-09", text: "To report a bug, open Settings (Ctrl+,) and pick Report a bug under Help & About: the form opens on GitHub and the diagnostics are copied, ready to paste." },
  { id: "nav-shortcuts", added: "2026-11-28", text: "Press Alt+1 through Alt+6 to jump directly between Players, Staff, Clubs, Squad, Shortlists and Database." },
  { id: "squad-multi-role", added: "2026-11-28", text: "In Transfer targets on the Squad screen, toggle multiple role chips (or Any) to find players who fit any of those roles at the position." },
  { id: "theme-swatches", added: "2026-11-29", text: "In Settings (Ctrl+,) under Appearance, pick any theme swatch or turn on System (Auto) to pair your favourite Dark and Light themes." },
  { id: "squad-analysis", added: "2026-11-29", text: "On the Squad screen, switch to Analysis to see the best formations for your squad, division benchmarks, and squad or per-player concerns." },
  { id: "search-quick-filters", added: "2026-12-02", text: "Type quick filters like wonderkids, highgrowth, free, expiring, myteam or !myteam directly in the search box, alone or combined with other filters." },
  { id: "high-growth-quick", added: "2026-12-02", text: "Use the High Growth (+15 / +20 / +30 / +40) quick filter or add the 3Y Growth and PA Gap columns to spot players forecast to improve the most." },
  { id: "table-hscroll", added: "2026-12-02", text: "When a table has extra columns, scroll horizontally by hovering the column headers with your mouse wheel, holding Shift+Wheel anywhere, or clicking/holding the floating ‹ › arrows." },
  { id: "profile-full-progress", added: "2026-12-02", text: "Click Full Profile in any profile drawer for a 2-column layout, and use a player's Versus tab to compare them against division benchmarks." },
  { id: "versus-ladder", added: "2026-12-03", text: "In a player's Versus tab, the ranking in the Vs. card shows the league's best at the chosen role and where the player stands; click a name to open that player." },
  { id: "trait-search", added: "2026-12-03", text: "Find players by trait: type trait and the start of its name in the search box and press Tab to pick it (!trait leaves it out), or pick several in the filter panel's Traits section; with Any, a ✓ column shows which each player has." },
  { id: "caps-search", added: "2026-12-03", text: "Type uncapped in the search box for players with no senior caps, or caps 50- for 50 or more; the International section of the filter panel has caps and youth caps too." },
  { id: "versus-ability-rows", added: "2026-12-03", text: "In a player's Versus tab, click Current Ability, 3Y Forecast CA or Potential Ability in the Vs. card to see the whole tab at that level." },
  { id: "squad-overview", added: "2026-12-05", text: "Open the Squad screen's Overview tab for your best XI, injuries, contracts, best youngsters and top performers, each with a link to the full list." },
  { id: "squad-overview-judge", added: "2026-12-05", text: "Switch Judge by to Forecast or PA on the Squad screen to see the Overview's Best XI and its Expiring contracts at that ability." },
  { id: "season-stats", added: "2026-12-05", text: "Filter players by this or last season's appearances, goals, assists and average rating in the Season stats section of the filter panel, or add them as columns." },
  { id: "best-xi-fit-only", added: "2026-12-05", text: "On the Squad screen, switch Best XI to Fit only to leave injured players out of the best XI and the Analysis formations." },
  { id: "profile-season-stats", added: "2026-12-08", text: "Open the Stats tab in a player's profile to see his league and cup statistics for this and last season, per 90 minutes or as totals." },
  { id: "best-xi-shape", added: "2026-12-08", text: "On the Squad screen's Overview, switch between Best XI and Your XI to compare the app's best eleven with the one you picked in FM." },
  { id: "shortlists-extras", added: "2026-12-07", text: "On the Shortlists screen, use ↑/↓ to switch lists, press N to start a new list, click the copy icon beside the list title to copy names, or click Undo within 8 seconds after any bulk change." },
  { id: "squad-development", added: "2026-12-07", text: "Scroll below the pitch on Squad → Players to track squad and loanee CA, value, and attribute movers across scans, or add CA Change and Value Change columns in Players." },
  { id: "compare-baseline", added: "2026-12-07", text: "In a comparison, turn on vs. Baseline (or click the pin on any player) to move them to the first column and see +/− differences against them." },
  { id: "nfs-value", added: "2026-12-10", text: "Players who are not for sale show FM Companion's estimate, marked NFS ~: hover it to see the likely range." },
  { id: "club-chip", added: "2026-12-11", text: "Click your club at the top right to see the save, the in-game date and the last scan, and to open the Database screen." },
  { id: "save-rename-merge", added: "2026-12-14", text: "Renamed a save or moved it between Cloud and Local? Click Continue in the rename banner, or merge saves on the Database screen, to keep your shortlists, notes and history." },
  { id: "language-setting", added: "2026-12-17", text: "Switch the app's language (English, Español, Português, Français, Deutsch) in Settings (Ctrl+,) under General." },
];

/**
 * The order to show the tips in: those not seen yet first, newest first (a later date, then further down the list);
 * then the seen ones in an order shuffled by `random` (a function giving numbers from 0 up to 1, like `Math.random`).
 * Every tip appears exactly once.
 */
export function tipOrder(tips: Tip[], seen: ReadonlySet<string>, random: () => number): Tip[] {
  const newest = (a: [Tip, number], b: [Tip, number]) => (a[0].added === b[0].added ? b[1] - a[1] : a[0].added < b[0].added ? 1 : -1);
  const indexed = tips.map((t, i) => [t, i] as [Tip, number]);
  const unseen = indexed.filter(([t]) => !seen.has(t.id)).sort(newest).map(([t]) => t);
  const old = indexed.filter(([t]) => seen.has(t.id)).map(([t]) => t);
  // Fisher-Yates
  for (let i = old.length - 1; i > 0; i--) {
    const j = Math.min(i, Math.floor(random() * (i + 1)));
    [old[i], old[j]] = [old[j], old[i]];
  }
  return [...unseen, ...old];
}

/** The ids worth remembering: those of tips that still exist (a removed tip's id is dropped), plus the one just shown. */
export function markSeen(seen: readonly string[], id: string, tips: Tip[] = TIPS): string[] {
  const live = new Set(tips.map((t) => t.id));
  return [...new Set([...seen, id])].filter((s) => live.has(s));
}
