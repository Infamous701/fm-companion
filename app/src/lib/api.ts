// The UI's only way to the data: one typed function per Tauri command. The types come from
// bindings.ts, which is generated from the Rust types (cargo test -p fm-app --test bindings).

import { invoke } from "@tauri-apps/api/core";
import { beginLoad, endLoad } from "./loading";
import { withTraitColumns } from "./traits";
import type {
  AppSummary,
  ScanInfo,
  SaveOverview,
  SaveRenameMatch,
  Diagnostics,
  UpdateInfo,
  AtPa,
  ClubProfile,
  ClubRow,
  DevelopmentRange,
  NationalProfile,
  DepthEntry,
  OptionsPage,
  OptionsQuery,
  FieldDef,
  LayoutStatus,
  Page,
  PersonHit,
  PersonLists,
  PhotosStatus,
  PlaceHit,
  PlayerProfile,
  PlayerRow,
  PlayerVsLeague,
  Preset,
  PresetDef,
  Query,
  ScanStatus,
  ShortlistEntry,
  Shortlist,
  SimilarPlayer,
  SimilarPlayersQuery,
  SquadAnalysisOptions,
  SquadAnalysisView,
  SquadDevelopmentView,
  SquadOverview,
  SquadMode,
  SquadSelection,
  SquadView,
  StaffOptionRow,
  StaffOptionsQuery,
  StaffProfile,
  StaffRow,
  StaffSquadView,
  Subject,
  Suggested,
} from "../bindings";

/** A command failed: the message is already written for the user. */
export class ApiError extends Error {}

/** Commands that run in the background or silently and should not show the global loading bar. */
const QUIET_COMMANDS = new Set([
  "scan_status",
  "show_window",
  "setting_get",
  "setting_set",
  "photos_status",
  "layout_status_cmd",
  "person_photo",
  "update_check",
  "update_install",
  "save_rename_match",
]);

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const track = !QUIET_COMMANDS.has(command);
  if (track) beginLoad();
  try {
    return await invoke<T>(command, args);
  } catch (e) {
    throw new ApiError(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
  } finally {
    if (track) endLoad();
  }
}

export const api = {
  summary: () => call<AppSummary>("summary"),
  latestScan: () => call<ScanInfo | null>("latest_scan"),
  saveRenameMatch: () => call<SaveRenameMatch | null>("save_rename_match"),
  listSaves: () => call<SaveOverview[]>("list_saves"),
  dismissSaveMatch: (saveId: number, otherSaveId: number) =>
    call<void>("dismiss_save_match", { saveId, otherSaveId }),
  mergeSaves: (fromSaveId: number, intoSaveId: number) =>
    call<void>("merge_saves", { fromSaveId, intoSaveId }),
  layoutStatus: () => call<LayoutStatus>("layout_status_cmd"),

  searchPeople: (text: string) => call<PersonHit[]>("search_people", { text }),
  searchPlayers: (text: string) => call<PersonHit[]>("search_players", { text }),
  searchStaff: (text: string) => call<PersonHit[]>("search_staff", { text }),
  searchPlaces: (text: string) => call<PlaceHit[]>("search_places", { text }),
  listPlayers: (query: Query) => call<Page<PlayerRow>>("list_players", { query }),
  listStaff: (query: Query) => call<Page<StaffRow>>("list_staff", { query }),
  listClubs: (query: Query) => call<Page<ClubRow>>("list_clubs", { query }),
  fieldCatalogue: (subject: Subject) => call<FieldDef[]>("field_catalogue", { subject }).then(withTraitColumns),
  suggest: (subject: Subject, field: string, prefix: string) => call<Suggested>("suggest", { subject, field, prefix }),
  presets: (subject: Subject) => call<Preset[]>("presets", { subject }),
  presetSave: (name: string, subject: Subject, def: PresetDef) => call<number>("preset_save", { name, subject, def }),
  presetDelete: (id: number) => call<boolean>("preset_delete", { id }),
  playerProfile: (uid: number) => call<PlayerProfile | null>("player_profile", { uid }),
  playerVsLeague: (
    uid: number,
    competitionUid?: number,
    mySquad?: boolean,
    role?: string,
    position?: string,
    mode?: "now" | "forecast" | "pa",
  ) =>
    call<PlayerVsLeague | null>("player_vs_league", {
      uid,
      competitionUid: competitionUid ?? null,
      mySquad: mySquad ?? false,
      role: role ?? null,
      position: position ?? null,
      mode: mode ?? null,
    }),
  similarPlayers: (uid: number, query?: Partial<SimilarPlayersQuery>) =>
    call<SimilarPlayer[]>("similar_players", {
      uid,
      query: {
        younger: query?.younger ?? false,
        cheaper: query?.cheaper ?? false,
        exclude_my_club: query?.exclude_my_club ?? false,
        limit: query?.limit ?? null,
      },
    }),
  /** Role-focused heuristic projection spending remaining CA budget toward a specific role's attributes. */
  playerAtPaForRole: (uid: number, position: string, role: string, targetCa?: number) =>
    call<AtPa | null>("player_at_pa_for_role", { uid, position, role, targetCa: targetCa ?? null }),
  staffProfile: (uid: number) => call<StaffProfile | null>("staff_profile", { uid }),
  clubProfile: (uid: number) => call<ClubProfile | null>("club_profile", { uid }),
  /** The user's club as a squad, in the shape of the user's tactic (no XI, and a reason, without one). */
  squad: (mode: SquadMode, selection: SquadSelection = "mine") => call<SquadView | null>("squad", { mode, selection }),
  /** Best formations, squad areas of concern, and per-player concerns. */
  squadAnalysis: (options: SquadAnalysisOptions) =>
    call<SquadAnalysisView | null>("squad_analysis", { options }),
  /** Finances and contracts, injuries and best youth for the Squad Overview tab. */
  squadOverview: () => call<SquadOverview | null>("squad_overview"),
  /** Historical CA, PA, value, and attribute development for the user's club across scans. */
  squadDevelopment: (range: DevelopmentRange = "all") =>
    call<SquadDevelopmentView | null>("squad_development", { range }),
  /** Players elsewhere who beat the starter of a slot in his role (Best available, or within limits). */
  squadOptions: (query: OptionsQuery) => call<OptionsPage>("squad_options", { query }),
  /** The club's players at a position scored in one chosen role, best first, the XI tagged (the role picker). */
  squadRole: (position: string, role: string, mode: SquadMode, selection: SquadSelection = "mine") =>
    call<DepthEntry[]>("squad_role", { position, role, mode, selection }),
  /** Backroom staff coverage overview for the user's club. */
  staffSquad: (atPa: boolean) => call<StaffSquadView | null>("staff_squad", { atPa }),
  /** Better staff targets elsewhere (or free agents) who beat `query.above` in `query.area_id`. */
  staffOptions: (query: StaffOptionsQuery) => call<StaffOptionRow[]>("staff_options", { query }),
  /** The roles offered at a position. */
  rolesAt: (position: string) => call<string[]>("roles_at", { position }),
  /** A nation's national teams, men's and women's, with everyone in their squads. */
  nationalProfile: (uid: number) => call<NationalProfile | null>("national_profile", { uid }),
  /** The photo the game uses for this person, as a data URL; null when the game's pictures have none. */
  personPhoto: (uid: number) => call<string | null>("person_photo", { uid }),
  photosStatus: () => call<PhotosStatus>("photos_status"),
  /** A report for a bug report, with the person's user name, home folder and save name left out. */
  diagnostics: () => call<Diagnostics>("diagnostics_report"),
  /** The licences of the open-source software built into the app, as one text. */
  thirdPartyNotices: () => call<string>("third_party_notices"),
  /** Whether Football Manager is running (the process list only; the game is not opened). */
  gameRunning: () => call<boolean>("game_running"),
  /** Opens the project's issues (only those) in the browser. */
  openIssues: (url: string) => call<void>("open_issues", { url }),
  /** Opens the project's Ko-fi support page in the browser. */
  openSupport: () => call<void>("open_support"),
  /** Opens the project's public changelog page in the browser. */
  openChangelog: () => call<void>("open_changelog"),
  /** The newer version the website offers, or null when this is the newest. */
  updateCheck: () => call<UpdateInfo | null>("update_check"),
  /** Downloads, checks and installs the newer version; the app then closes and the new one starts. False when nothing was newer. */
  updateInstall: () => call<boolean>("update_install"),
  /** Opens the folder that holds app.log. */
  openLogFolder: () => call<void>("open_log_folder"),
  /** Opens the system's folder chooser; the folder picked, or null if the user cancelled. */
  photosPickFolder: () => call<string | null>("photos_pick_folder"),
  /** Uses this folder for pictures and remembers it; null goes back to finding it automatically. */
  photosSetFolder: (path: string | null) => call<PhotosStatus>("photos_set_folder", { path }),

  // shortlists and notes, for the save of the latest scan
  shortlists: () => call<Shortlist[]>("shortlists"),
  /** Everyone on the save's lists, one entry per person and list. */
  shortlistEntries: () => call<ShortlistEntry[]>("shortlist_entries"),
  shortlistCreate: (name: string) => call<number>("shortlist_create", { name }),
  shortlistRename: (id: number, name: string) => call<void>("shortlist_rename", { id, name }),
  shortlistDelete: (id: number) => call<boolean>("shortlist_delete", { id }),
  /** Makes another list the save's default (the one a star adds to). */
  shortlistSetDefault: (id: number) => call<void>("shortlist_set_default", { id }),
  /** Puts a person on a list (`on`) or takes them off; `list` null is the default list. The list's id. */
  shortlistSet: (uid: number, list: number | null, on: boolean) => call<number>("shortlist_set", { uid, list, on }),
  /** Several people at once: put on a list (how many were new), off a list or, with null, off every list (how many
   *  entries went), moved from one list to another (how many moved). */
  shortlistAddMany: (uids: number[], list: number) => call<number>("shortlist_add_many", { uids, list }),
  shortlistRemoveMany: (uids: number[], list: number | null) => call<number>("shortlist_remove_many", { uids, list }),
  shortlistRestore: (entries: ShortlistEntry[]) => call<number>("shortlist_restore", { entries }),
  shortlistMove: (uids: number[], from: number, to: number) => call<number>("shortlist_move", { uids, from, to }),
  /** Takes a person off every list; how many they were on. */
  shortlistClear: (uid: number) => call<number>("shortlist_clear", { uid }),
  personLists: (uid: number) => call<PersonLists>("person_lists", { uid }),
  /** Sets the note on a person; empty removes it. */
  noteSet: (uid: number, note: string) => call<void>("note_set", { uid, note }),

  settingGet: (key: string) => call<string | null>("setting_get", { key }),
  scanStatus: () => call<ScanStatus>("scan_status"),
  /** Shows the main window, which starts hidden so no blank window shows while the page loads. */
  showWindow: () => call<void>("show_window"),
  /** Expands the compact borderless startup window into the full decorated, maximized main app window. */
  enterMainWindow: () => call<void>("enter_main_window"),
  /** Closes the app directly from the borderless startup / welcome window. */
  closeSplash: () => call<void>("close_splash"),
  scanStart: () => call<boolean>("scan_start"),
  /** Remembers `name` as the user's manager (the scan could not tell whose save it is) and scans again. */
  scanAsManager: (name: string) => call<boolean>("scan_as_manager", { name }),
  /** Ask before the window closes (on), or stop asking. */
  closeGuardSet: (on: boolean) => call<void>("close_guard_set", { on }),
  /** The "Close FM Companion?" question is on screen, so the close waits for the user. */
  closeGuardAnswered: () => call<void>("close_guard_answered"),
  /** The user said close. */
  closeConfirmed: () => call<void>("close_confirmed"),

  settingSet: (key: string, value: string) => call<void>("setting_set", { key, value }),
};
