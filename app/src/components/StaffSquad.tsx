import { useEffect, useMemo, useState } from "react";
import type {
  ClubRow,
  StaffAreaStatus,
  StaffAreaSummary,
  StaffOptionRow,
  StaffSquadView,
} from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatMonthYear } from "../lib/format";
import { attributeLabel } from "../lib/groups";
import { preferredJobName, staffJobLabel } from "../lib/jobs";
import { formatWage } from "../lib/money";
import { loadJson, saveJson } from "../lib/persist";
import { limitFromText, limitText } from "../lib/squad";
import { ListBadge, ListPhoto } from "./Badge";

const TARGET_MODE_KEY = "squad.staff.options.mode";
const FREE_ONLY_KEY = "squad.staff.options.free";
const PREF_ONLY_KEY = "squad.staff.options.pref";

type TargetMode = "anywhere" | "realistic";
const isTargetMode = (v: unknown): v is TargetMode => v === "anywhere" || v === "realistic";
const isBool = (v: unknown): v is boolean => typeof v === "boolean";
const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

const STATUS_LABEL: Record<StaffAreaStatus, string> = {
  missing: "Missing",
  thin: "Thin",
  covered: "Covered",
};

const GROUPS = ["Coaching", "Recruitment", "Medical", "Management"] as const;

export function StaffSquad({
  view,
  club,
  onOpen,
}: {
  view: StaffSquadView;
  club: ClubRow | null;
  onOpen: (uid: number) => void;
}) {
  const { dataVersion, money } = useApp();
  const [selectedId, setSelectedId] = useState<string>(() => {
    const firstGap = view.areas.find((a) => a.status !== "covered");
    return firstGap?.id ?? view.areas[0]?.id ?? "attacking";
  });
  const [panel, setPanel] = useState<"staff" | "targets">("staff");
  const [targetMode, setTargetMode] = useState<TargetMode>(() =>
    loadJson(TARGET_MODE_KEY, "realistic", isTargetMode),
  );
  const [freeOnly, setFreeOnly] = useState<boolean>(() => loadJson(FREE_ONLY_KEY, false, isBool));
  const [prefOnly, setPrefOnly] = useState<boolean>(() => loadJson(PREF_ONLY_KEY, false, isBool));

  const wageKey = `squad.staff.maxWage.${view.club_uid}`;
  const storedWage = loadJson<number | null>(
    wageKey,
    null,
    (v): v is number | null => v === null || (typeof v === "number" && Number.isFinite(v)),
  );
  const [editedWage, setEditedWage] = useState<number | null | undefined>(undefined);
  const maxWageLimit = editedWage !== undefined ? editedWage : (storedWage ?? view.top_wage ?? null);
  const [typedWage, setTypedWage] = useState<string | null>(null);
  const [wageProblem, setWageProblem] = useState<string | null>(null);

  const [targets, setTargets] = useState<StaffOptionRow[] | null>(null);
  const [targetError, setTargetError] = useState<string | null>(null);

  const area = useMemo<StaffAreaSummary | null>(
    () => view.areas.find((a) => a.id === selectedId) ?? view.areas[0] ?? null,
    [view.areas, selectedId],
  );

  const counts = useMemo(() => {
    let covered = 0;
    let thin = 0;
    let missing = 0;
    for (const a of view.areas) {
      if (a.status === "covered") covered += 1;
      else if (a.status === "thin") thin += 1;
      else missing += 1;
    }
    return { covered, thin, missing };
  }, [view.areas]);

  const realistic = targetMode === "realistic";
  const effectiveMaxWage = realistic ? maxWageLimit : null;
  const aboveScore = area?.best_score ?? 0;

  useEffect(() => {
    if (!area) return;
    let cancelled = false;
    setTargets(null);
    setTargetError(null);
    api
      .staffOptions({
        area_id: area.id,
        at_pa: view.at_pa,
        above: aboveScore,
        limit: 12,
        filters: {
          free_agents_only: freeOnly,
          realistic_rep: realistic,
          max_wage: effectiveMaxWage,
          preferred_job_only: prefOnly,
        },
      })
      .then((rows) => !cancelled && setTargets(rows))
      .catch((e) => !cancelled && setTargetError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [area?.id, view.at_pa, aboveScore, freeOnly, realistic, effectiveMaxWage, prefOnly, dataVersion]);

  const chooseTargetMode = (m: TargetMode) => {
    saveJson(TARGET_MODE_KEY, m);
    setTargetMode(m);
  };

  const toggleFree = () => {
    const next = !freeOnly;
    saveJson(FREE_ONLY_KEY, next);
    setFreeOnly(next);
  };

  const togglePref = () => {
    const next = !prefOnly;
    saveJson(PREF_ONLY_KEY, next);
    setPrefOnly(next);
  };

  const applyWage = () => {
    if (typedWage === null) return;
    const parsed = limitFromText(typedWage, "wage", money);
    if ("err" in parsed) {
      setWageProblem(`Wage: ${parsed.err}`);
      return;
    }
    setWageProblem(null);
    setTypedWage(null);
    setEditedWage(parsed.pounds);
    saveJson(wageKey, parsed.pounds);
  };

  return (
    <div className="squad-body squad-body-wide staff-body-wide">
      <section className="card staff-squad-overview" aria-label="Backroom staff coverage">
        <div className="staff-squad-summary">
          <span className="staff-pill staff-pill-covered">{counts.covered} covered</span>
          <span className="staff-pill staff-pill-thin">{counts.thin} thin</span>
          <span className="staff-pill staff-pill-missing">{counts.missing} missing</span>
          <span className="muted staff-total">{view.total_staff} staff at club</span>
        </div>

        {GROUPS.map((group) => {
          const items = view.areas.filter((a) => a.group === group);
          if (items.length === 0) return null;
          return (
            <div key={group} className="staff-group">
              <h3 className="staff-group-title">{group}</h3>
              <div className="staff-area-grid">
                {items.map((a) => {
                  const active = area?.id === a.id;
                  return (
                    <button
                      key={a.id}
                      type="button"
                      className={`staff-area-card staff-status-${a.status}${active ? " is-selected" : ""}`}
                      aria-pressed={active}
                      onClick={() => setSelectedId(a.id)}
                    >
                      <div className="staff-area-top">
                        <span className="staff-area-name">{a.label}</span>
                        <span className={`staff-badge staff-badge-${a.status}`}>{STATUS_LABEL[a.status]}</span>
                      </div>
                      <div className="staff-area-meta">
                        <span className="staff-area-score">
                          {a.best_score !== null ? a.best_score.toFixed(1) : "—"}
                        </span>
                        <span className="muted staff-area-best">
                          {a.best_name ? a.best_name : "No cover"}
                        </span>
                        <span className="muted staff-area-count">{a.count}</span>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          );
        })}
      </section>

      <div className="squad-panels-grid" data-active-panel={panel}>
        <div className="squad-panel-bar squad-panel-bar-narrow">
          <div className="squad-switch squad-panel-tabs" role="group" aria-label="Staff panel">
            <button type="button" aria-pressed={panel === "staff"} onClick={() => setPanel("staff")}>
              Club staff
            </button>
            <button type="button" aria-pressed={panel === "targets"} onClick={() => setPanel("targets")}>
              Better targets
            </button>
          </div>
        </div>

        <div className="squad-col-depth">
          {area && (
            <section className="card squad-depth" aria-label={`Club staff for ${area.label}`}>
              <h3>
                {area.label} <span className={`staff-badge staff-badge-${area.status}`}>{STATUS_LABEL[area.status]}</span>
              </h3>
              <p className="muted staff-key-attrs">
                Key attributes: {area.key_attributes.map(attributeLabel).join(", ")}
              </p>
              {area.staff.length === 0 ? (
                <p className="muted">
                  No one on your staff covers {area.label}. Check Better targets to find replacements.
                </p>
              ) : (
                <table className="squad-table">
                  <thead>
                    <tr>
                      <th>Staff</th>
                      <th>Job</th>
                      <th className="num">Age</th>
                      <th className="num">CA/PA</th>
                      <th className="num">{view.at_pa ? "PA score" : "Score"}</th>
                      <th className="num">Wage</th>
                      <th>Expires</th>
                    </tr>
                  </thead>
                  <tbody>
                    {area.staff.map((m) => (
                      <tr key={m.uid} className="squad-row" onClick={() => onOpen(m.uid)}>
                        <td className="squad-who">
                          <ListPhoto uid={m.uid} name={m.name} />
                          <ListBadge kind="nation" uid={m.nation_uid} />
                          <span>{m.name}</span>
                        </td>
                        <td className="muted">{staffJobLabel(m.job_type) || preferredJobName(m.preferred_job) || "—"}</td>
                        <td className="num">{m.age ?? "—"}</td>
                        <td className="num muted">
                          {m.ca ?? "—"}/{m.pa ?? "—"}
                        </td>
                        <td className="num">
                          <strong>{m.score.toFixed(1)}</strong>
                          {view.at_pa && m.score_at_pa > m.score_now && (
                            <span className="muted"> ({m.score_now.toFixed(1)})</span>
                          )}
                        </td>
                        <td className="num">{m.wage != null ? formatWage(m.wage, money) : "—"}</td>
                        <td className="muted">{formatMonthYear(m.contract_expires) || "—"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </section>
          )}
        </div>

        <div className="squad-col-options">
          {area && (
            <section className="card squad-depth" aria-label={`Better staff targets for ${area.label}`}>
            <div className="staff-targets-head">
              <h3>
                Targets for {area.label}{" "}
                <span className="muted">
                  {area.best_score !== null ? `· beating ${area.best_score.toFixed(1)}` : "· open role"}
                </span>
              </h3>
              <div className="squad-switch" role="group" aria-label="Target scope">
                <button
                  type="button"
                  aria-pressed={targetMode === "anywhere"}
                  onClick={() => chooseTargetMode("anywhere")}
                >
                  Best available
                </button>
                <button
                  type="button"
                  aria-pressed={targetMode === "realistic"}
                  onClick={() => chooseTargetMode("realistic")}
                  title={
                    club?.reputation_level
                      ? "Keeps contracted staff within your club's realistic reputation reach and optional wage cap (free agents always pass)."
                      : "Keeps contracted staff within realistic club reputation reach and optional wage cap."
                  }
                >
                  Realistic
                </button>
              </div>
            </div>

            <div className="squad-filter-bar">
              <div className="squad-toggles">
                <button type="button" className="squad-toggle" aria-pressed={freeOnly} onClick={toggleFree}>
                  Free agents only
                </button>
                <button type="button" className="squad-toggle" aria-pressed={prefOnly} onClick={togglePref}>
                  Preferred job match
                </button>
              </div>
              {realistic && (
                <label className="squad-limit">
                  <span className="muted">Max wage/wk</span>
                  <input
                    type="text"
                    value={typedWage ?? limitText(maxWageLimit, "wage", money)}
                    onChange={(e) => {
                      setWageProblem(null);
                      setTypedWage(e.target.value);
                    }}
                    onBlur={applyWage}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") applyWage();
                    }}
                    placeholder="No cap"
                    aria-label="Max weekly wage"
                  />
                </label>
              )}
            </div>
            {wageProblem && <p className="field-error">{wageProblem}</p>}

            {targetError ? (
              <p className="field-error">{targetError}</p>
            ) : targets === null ? (
              <p className="muted">Looking…</p>
            ) : targets.length === 0 ? (
              <p className="muted">No staff match these filters.</p>
            ) : (
              <table className="squad-table">
                <thead>
                  <tr>
                    <th>Staff</th>
                    <th>Club</th>
                    <th>Job</th>
                    <th className="num">Age</th>
                    <th className="num">CA/PA</th>
                    <th className="num">{view.at_pa ? "PA score" : "Score"}</th>
                    <th className="num">Wage</th>
                  </tr>
                </thead>
                <tbody>
                  {targets.map((r) => {
                    const diff = area.best_score !== null ? r.score - area.best_score : null;
                    return (
                      <tr key={r.uid} className="squad-row" onClick={() => onOpen(r.uid)}>
                        <td className="squad-who">
                          <ListPhoto uid={r.uid} name={r.name} />
                          <ListBadge kind="nation" uid={r.nation_uid} />
                          <span>{r.name}</span>
                        </td>
                        <td className="muted">
                          {r.club_uid != null ? (
                            <span className="staff-club-cell">
                              <ListBadge kind="club" uid={r.club_uid} />
                              {r.club_name}
                            </span>
                          ) : (
                            "Free agent"
                          )}
                        </td>
                        <td className="muted">
                          {preferredJobName(r.preferred_job) || staffJobLabel(r.job_type) || "—"}
                        </td>
                        <td className="num">{r.age ?? "—"}</td>
                        <td className="num muted">
                          {r.ca ?? "—"}/{r.pa ?? "—"}
                        </td>
                        <td className="num">
                          <strong>{r.score.toFixed(1)}</strong>
                          {diff !== null && diff > 0 && <span className="staff-gain"> +{diff.toFixed(1)}</span>}
                        </td>
                        <td className="num">{r.wage != null ? formatWage(r.wage, money) : "Free"}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
          </section>
        )}
        </div>
      </div>
    </div>
  );
}
