import { useEffect, useState } from "react";
import type { ClubRow, DepthEntry, OtherPosition, SlotPick, SquadView, StaffSquadView } from "../bindings";
import { Badge, ListBadge, ListPhoto } from "../components/Badge";
import { BetterOptions } from "../components/BetterOptions";
import { Drawer } from "../components/Drawer";
import { OpenPerson } from "../components/ClubProfileView";
import { SquadPitch } from "../components/SquadPitch";
import { StaffSquad } from "../components/StaffSquad";
import { api } from "../lib/api";
import { LEVEL_KIND, levelWord, reputationLevelWord } from "../lib/clubLevels";
import { useApp } from "../lib/context";
import { formatDate } from "../lib/format";
import { formatMoney } from "../lib/money";
import { loadJson, saveJson } from "../lib/persist";
import {
  coverLabel,
  depthRows,
  NEEDS_RESCAN_TEXT,
  NO_CLUB_TEXT,
  NO_TACTIC_TEXT,
  otherTarget,
  resolvePick,
  roleTarget,
  savedLabel,
  scoreHeading,
  slotEmptyText,
  slotTarget,
  SQUAD_VIEWS,
  type Picked,
  type SquadViewChoice,
} from "../lib/squad";

type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: SquadView | null };
type StaffLoad = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: StaffSquadView | null };
type SquadTab = "players" | "staff";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

const VIEW_KEY = "squad.view";
const TAB_KEY = "squad.tab";
const isView = (v: unknown): v is SquadViewChoice => v === "now" || v === "pa";
const isTab = (v: unknown): v is SquadTab => v === "players" || v === "staff";

/**
 * The user's club: a header with its badge, nation and league; the best XI on a pitch in the shape of the user's own
 * tactic (read from the save file); a card of club facts; and the depth of the slot picked, with cover and future
 * cover. Without a tactic there is no XI: the card and the reason are shown instead.
 */
export function Squad() {
  const { dataVersion } = useApp();
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [staffLoad, setStaffLoad] = useState<StaffLoad>({ state: "loading" });
  const [club, setClub] = useState<ClubRow | null>(null);
  const [attempt, setAttempt] = useState(0);
  // today's scores or everyone at his potential, remembered between visits
  const [mode, setMode] = useState<SquadViewChoice>(() => loadJson(VIEW_KEY, "now", isView));
  const [tab, setTab] = useState<SquadTab>(() => loadJson(TAB_KEY, "players", isTab));
  // what is picked on the pitch: a slot (and its position, so a new scan keeps the same position on show) or a
  // position the tactic does not use
  const [selected, setSelected] = useState<Picked>({ index: 0, position: null, other: false });
  const [openPerson, setOpenPerson] = useState<{ kind: "player" | "staff"; uid: number } | null>(null);
  // the panel under the club card: who covers the slot, or who could replace the starter
  const [panel, setPanel] = useState<"depth" | "options">("depth");

  useEffect(() => {
    let cancelled = false;
    setClub(null); // never show the last club's facts under a new scan's club
    api
      .squad(mode === "pa")
      .then((value) => {
        if (cancelled) return;
        setLoad({ state: "ready", value });
        if (value) {
          api
            .clubProfile(value.club_uid)
            .then((p) => !cancelled && setClub(p?.club ?? null))
            .catch(() => !cancelled && setClub(null)); // the card is extra: the squad stands without it
        }
      })
      .catch((e) => !cancelled && setLoad({ state: "error", message: message(e) }));
    return () => {
      cancelled = true;
    };
  }, [dataVersion, attempt, mode]);

  useEffect(() => {
    if (tab !== "staff") return;
    let cancelled = false;
    setStaffLoad((prev) => (prev.state === "ready" ? prev : { state: "loading" }));
    api
      .staffSquad(mode === "pa")
      .then((value) => !cancelled && setStaffLoad({ state: "ready", value }))
      .catch((e) => !cancelled && setStaffLoad({ state: "error", message: message(e) }));
    return () => {
      cancelled = true;
    };
  }, [tab, dataVersion, attempt, mode]);

  const chooseMode = (m: SquadViewChoice) => {
    saveJson(VIEW_KEY, m);
    setMode(m);
  };
  const chooseTab = (t: SquadTab) => {
    saveJson(TAB_KEY, t);
    setTab(t);
  };

  if (load.state === "loading") return <p className="muted">Reading your squad…</p>;
  if (load.state === "error") {
    return (
      <section className="card problem" role="alert">
        <h2>The squad could not be read</h2>
        <p>{load.message}</p>
        <button
          className="btn"
          onClick={() => {
            setLoad({ state: "loading" });
            setAttempt((n) => n + 1);
          }}
        >
          Try again
        </button>
      </section>
    );
  }
  const view = load.value;
  if (view === null) return <p className="muted">{NO_CLUB_TEXT}.</p>;
  if (view.needs_rescan) return <p className="muted">{NEEDS_RESCAN_TEXT}</p>;

  const pick = resolvePick(view, selected);
  const slot = pick.kind === "slot" ? (view.slots[pick.index] ?? null) : null;
  const other = pick.kind === "other" ? (view.other_positions.find((p) => p.position === pick.position) ?? null) : null;
  const thisClub = club?.uid === view.club_uid ? club : null;

  return (
    <div className="squad-screen">
      <ClubHeader view={view} club={thisClub} tab={tab} onTab={chooseTab} />
      {tab === "staff" ? (
        staffLoad.state === "loading" ? (
          <p className="muted">Loading backroom staff…</p>
        ) : staffLoad.state === "error" ? (
          <p className="field-error">{staffLoad.message}</p>
        ) : staffLoad.value === null ? (
          <p className="muted">{NO_CLUB_TEXT}.</p>
        ) : (
          <StaffSquad
            view={staffLoad.value}
            club={thisClub}
            mode={mode}
            onMode={chooseMode}
            onOpen={(uid) => setOpenPerson({ kind: "staff", uid })}
          />
        )
      ) : slot === null && other === null ? (
        <div className="squad-side squad-side-alone">
          {thisClub && <ClubCard club={thisClub} />}
          <section className="card squad-notactic" role="note">
            <h3>Your tactic is not available</h3>
            <p className="muted">{view.tactic_note ?? NO_TACTIC_TEXT}</p>
          </section>
        </div>
      ) : (
        <div className="squad-body">
          <SquadPitch
            slots={view.slots}
            others={view.other_positions}
            selected={slot?.index ?? null}
            selectedOther={other?.position ?? null}
            onSelect={(i) => setSelected({ index: i, position: view.slots[i].position, other: false })}
            onSelectOther={(position) => setSelected({ index: 0, position, other: true })}
          />
          <div className="squad-side">
            {thisClub && <ClubCard club={thisClub} />}
            <SidePanels
              key={other ? `o-${other.position}` : `s-${slot?.index}`}
              view={view}
              club={thisClub}
              slot={slot}
              other={other}
              mode={mode}
              onMode={chooseMode}
              panel={panel}
              onPanel={setPanel}
              onOpen={(uid) => setOpenPerson({ kind: "player", uid })}
            />
          </div>
        </div>
      )}
      {openPerson !== null && (
        <Drawer
          title={openPerson.kind === "staff" ? "Staff profile" : "Player profile"}
          onClose={() => setOpenPerson(null)}
        >
          <OpenPerson person={openPerson} />
        </Drawer>
      )}
    </div>
  );
}

function ClubHeader({
  view,
  club,
  tab,
  onTab,
}: {
  view: SquadView;
  club: ClubRow | null;
  tab: SquadTab;
  onTab: (t: SquadTab) => void;
}) {
  const level = reputationLevelWord(club?.reputation_level);
  const saved = savedLabel(view.tactic?.saved_at);
  const caption = view.tactic ? [view.tactic.name || "Your tactic", saved].filter(Boolean).join(" · ") : null;
  const title = [
    saved && `${saved} (the tactic is read from the save file when you press Update).`,
    "Roles are not read yet: each position uses the player's best role there.",
  ]
    .filter(Boolean)
    .join(" ");
  // the tactic shown is an older one: the latest read of the save failed (visible, not only in a tooltip)
  const stale = view.tactic ? view.tactic_note : null;
  return (
    <header className="squad-head">
      <Badge kind="club" uid={view.club_uid} className="squad-crest" />
      <div className="squad-head-text">
        <h2 className="squad-title">{view.club_name}</h2>
        <div className="squad-head-facts">
          {club?.nation && (
            <span>
              <Badge kind="nation" uid={club.nation_uid} className="squad-head-pic" /> {club.nation}
            </span>
          )}
          {club?.division && (
            <span>
              <Badge kind="competition" uid={club.competition_uid} className="squad-head-pic" /> {club.division}
            </span>
          )}
          {level && <span>{level} reputation</span>}
        </div>
      </div>
      <div className="squad-head-actions">
        <div className="squad-switch" role="group" aria-label="Squad view">
          <button type="button" aria-pressed={tab === "players"} onClick={() => onTab("players")}>
            Players
          </button>
          <button type="button" aria-pressed={tab === "staff"} onClick={() => onTab("staff")}>
            Staff
          </button>
        </div>
        {tab === "players" && caption && (
          <div className="squad-shape-box">
            <span className="squad-shape" title={title}>
              {caption}
            </span>
          </div>
        )}
      </div>
      {tab === "players" && stale && (
        <p className="squad-note" role="note">
          The last read of your save failed, so this is the tactic as of the read before: {stale}
        </p>
      )}
    </header>
  );
}

function ClubCard({ club }: { club: ClubRow }) {
  const { money } = useApp();
  const facts: [string, string][] = [
    ["Head coach", club.head_coach ?? ""],
    ["Balance", club.balance == null ? "" : formatMoney(club.balance, money)],
    ["Training", levelWord(LEVEL_KIND.training_facilities, club.training_facilities)],
    ["Youth facilities", levelWord(LEVEL_KIND.youth_facilities, club.youth_facilities)],
    ["Captain", club.captain ?? ""],
    ["Vice captain", club.vice_captain ?? ""],
  ].filter(([, v]) => v !== "") as [string, string][];
  if (facts.length === 0) return null;
  return (
    <section className="card squad-club" aria-label="Club">
      <dl>
        {facts.map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
      </dl>
    </section>
  );
}

/** The club's players at a position, ranked; nobody starts here (a position the tactic does not use, or one role picked). */
function RankPanel({
  position,
  note,
  depth,
  slots,
  atPa,
  onOpen,
}: {
  position: string;
  note: string;
  depth: DepthEntry[];
  slots: SlotPick[];
  atPa: boolean;
  onOpen: (uid: number) => void;
}) {
  const [all, setAll] = useState(false);
  const rows = depthRows(depth, all);
  return (
    <section className="card squad-depth" aria-label={`Squad at ${position}`}>
      <h3>
        {position} <span className="muted">· {note}</span>
      </h3>
      {depth.length === 0 ? (
        <p className="muted">{slotEmptyText()}</p>
      ) : (
        <>
          <table className="squad-table">
            <thead>
              <tr>
                <th>Player</th>
                <th className="num">Age</th>
                <th>Contract</th>
                <th>Role</th>
                <th className="num">{scoreHeading(atPa)}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((e) => (
                <tr key={e.uid} data-dim={!e.first_team}>
                  <td className="squad-who">
                    <div className="squad-who-in">
                      <ListPhoto uid={e.uid} name={e.name} />
                      <ListBadge kind="nation" uid={e.nation_uid} />
                      <button type="button" className="link-button" onClick={() => onOpen(e.uid)}>
                        {e.name}
                      </button>
                      {e.starts_at !== null && slots[e.starts_at] && (
                        <span className="squad-tag starts" title="He starts in your XI, at another position">
                          Starts at {slots[e.starts_at].position}
                        </span>
                      )}
                      {!e.first_team && (
                        <span className="squad-tag" title="Youth or B team">
                          Youth / B team
                        </span>
                      )}
                    </div>
                  </td>
                  <td className="num squad-age">{e.age ?? ""}</td>
                  <td className="squad-contract">{e.contract_expires ? formatDate(e.contract_expires) : ""}</td>
                  <td className="squad-role">{e.role}</td>
                  <td className="num">{e.score.toFixed(1)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {depth.length > rows.length && (
            <button type="button" className="btn quiet squad-more" onClick={() => setAll(true)}>
              Show all ({depth.length})
            </button>
          )}
        </>
      )}
    </section>
  );
}

/**
 * The side panel for the picked position: the tabs, the role picker and the CA | PA switch on one row, then the squad
 * there or the transfer targets. A role picked scores both lists in it (the club's best in it is the bar to beat);
 * without one, a slot uses its starter's role and an unused position each player's best.
 */
function SidePanels({
  view,
  club,
  slot,
  other,
  mode,
  onMode,
  panel,
  onPanel,
  onOpen,
}: {
  view: SquadView;
  club: ClubRow | null;
  slot: SlotPick | null;
  other: OtherPosition | null;
  mode: SquadViewChoice;
  onMode: (m: SquadViewChoice) => void;
  panel: "depth" | "options";
  onPanel: (p: "depth" | "options") => void;
  onOpen: (uid: number) => void;
}) {
  const { dataVersion } = useApp();
  const position = other ? other.position : (slot?.position ?? "");
  const [role, setRole] = useState<string | null>(null);
  const [roles, setRoles] = useState<string[]>([]);
  // the rows of the picked role, with what they were read for: a result for another role, view or scan is not shown
  const [chosen, setChosen] = useState<{ role: string; atPa: boolean; version: number; rows: DepthEntry[] } | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .rolesAt(position)
      .then((r) => !cancelled && setRoles(r))
      .catch(() => !cancelled && setRoles([]));
    return () => {
      cancelled = true;
    };
  }, [position]);

  useEffect(() => {
    setChosen(null);
    if (role === null) return;
    let cancelled = false;
    api
      .squadRole(position, role, view.at_pa)
      .then((rows) => !cancelled && setChosen({ role, atPa: view.at_pa, version: dataVersion, rows }))
      .catch(() => !cancelled && setChosen({ role, atPa: view.at_pa, version: dataVersion, rows: [] }));
    return () => {
      cancelled = true;
    };
  }, [position, role, view.at_pa, dataVersion]);

  const ready = role !== null && chosen?.role === role && chosen.atPa === view.at_pa && chosen.version === dataVersion ? chosen : null;
  const target = role !== null ? (ready ? roleTarget(position, role, ready.rows) : null) : other ? otherTarget(other) : slot ? slotTarget(slot) : null;

  return (
    <>
      <div className="squad-panel-bar">
        <div className="squad-switch squad-panel-tabs" role="group" aria-label="Panel">
          <button type="button" aria-pressed={panel === "depth"} onClick={() => onPanel("depth")}>
            {other || role !== null ? "Squad" : "Depth"}
          </button>
          <button type="button" aria-pressed={panel === "options"} onClick={() => onPanel("options")}>
            Transfer targets
          </button>
        </div>
        <label className="squad-role-pick">
          <span className="muted">Role</span>
          <select value={role ?? ""} onChange={(e) => setRole(e.target.value === "" ? null : e.target.value)} aria-label="Role to score in">
            <option value="">{other || !slot?.starter ? "Best role" : "Starter's role"}</option>
            {roles.map((r) => (
              <option key={r} value={r}>
                {r}
              </option>
            ))}
          </select>
        </label>
        <div
          className="squad-switch squad-view-switch"
          role="group"
          aria-label="Judge the squad"
          title="CA: today's scores. PA: everyone judged at his potential, a projection of what he could be and not a forecast (it can lower an older player's score)"
        >
          {SQUAD_VIEWS.map((o) => (
            <button key={o.value} type="button" aria-pressed={mode === o.value} onClick={() => onMode(o.value)}>
              {o.label}
            </button>
          ))}
        </div>
      </div>
      {panel === "depth" ? (
        role !== null ? (
          ready ? (
            <RankPanel position={position} note={`as ${role}`} depth={ready.rows} slots={view.slots} atPa={view.at_pa} onOpen={onOpen} />
          ) : (
            <p className="muted">Looking…</p>
          )
        ) : other ? (
          <RankPanel position={other.position} note="not in your formation" depth={other.depth} slots={view.slots} atPa={view.at_pa} onOpen={onOpen} />
        ) : (
          slot && <DepthPanel key={slot.index} slot={slot} atPa={view.at_pa} onOpen={onOpen} />
        )
      ) : target ? (
        <BetterOptions key={`${view.club_uid}-${position}-${role ?? "auto"}-${dataVersion}`} target={target} view={view} club={club} onOpen={onOpen} />
      ) : (
        <p className="muted">Looking…</p>
      )}
    </>
  );
}

function DepthPanel({ slot, atPa, onOpen }: { slot: SlotPick; atPa: boolean; onOpen: (uid: number) => void }) {
  const [all, setAll] = useState(false);
  const rows = depthRows(slot.depth, all);
  return (
    <section className="card squad-depth" aria-label={`Depth at ${slot.position}`}>
      <h3>
        {slot.position} <span className="squad-cover-word" data-cover={slot.cover.toLowerCase()}>· {coverLabel(slot.cover, slot.needed)}</span>
        {slot.future_cover && <span className="squad-future-word"> · future cover</span>}
      </h3>
      {slot.depth.length === 0 ? (
        <p className="muted">{slotEmptyText()}</p>
      ) : (
        <>
          <table className="squad-table">
            <thead>
              <tr>
                <th>Player</th>
                <th className="num">Age</th>
                <th>Contract</th>
                <th>Role</th>
                <th className="num">{scoreHeading(atPa)}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((e) => (
                <tr key={e.uid} data-starter={e.starter} data-dim={!e.first_team}>
                  <td className="squad-who">
                    <div className="squad-who-in">
                      <ListPhoto uid={e.uid} name={e.name} />
                    <ListBadge kind="nation" uid={e.nation_uid} />
                    <button type="button" className="link-button" onClick={() => onOpen(e.uid)}>
                      {e.name}
                    </button>
                    {e.starter && <span className="squad-tag starts">Starts</span>}
                    {!e.first_team && (
                      <span
                        className="squad-tag"
                        data-future={e.future}
                        title={
                          e.starter
                            ? "Starts, but is in a youth or B team"
                            : "Youth or B team: not counted as cover until he is in the first team"
                        }
                      >
                        {e.future ? "Future cover" : "Youth / B team"}
                      </span>
                    )}
                    </div>
                  </td>
                  <td className="num squad-age">{e.age ?? ""}</td>
                  <td className="squad-contract">{e.contract_expires ? formatDate(e.contract_expires) : ""}</td>
                  <td className="squad-role">{e.role}</td>
                  <td className="num">{e.score.toFixed(1)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {slot.depth.length > rows.length && (
            <button type="button" className="btn quiet squad-more" onClick={() => setAll(true)}>
              Show all ({slot.depth.length})
            </button>
          )}
        </>
      )}
    </section>
  );
}
