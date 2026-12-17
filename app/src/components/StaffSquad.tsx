import { useMemo, useEffect, useState } from "react";
import type {
  ClubRow,
  StaffAreaSummary,
  StaffOptionOrder,
  StaffOptionRow,
  StaffSquadView,
} from "../bindings";
import { t } from "../i18n";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { segmentKeyDown } from "../lib/tabs";
import { formatMonthYear } from "../lib/format";
import { attributeLabel } from "../lib/groups";
import { preferredJobName, staffJobLabel } from "../lib/jobs";
import { CURRENCIES, WAGE_PERIODS, formatWage } from "../lib/money";
import { useNav } from "../lib/nav";
import { loadJson, saveJson } from "../lib/persist";
import { abilityBand, ratingBand } from "../lib/ratings";
import { formatScore } from "../lib/roles";
import { limitFromText, limitText } from "../lib/squad";
import {
  attentionRoles,
  childAreas,
  defaultSelectedRoleId,
  departmentSummary,
  effectiveRoleStatus,
  expiringStaff,
  formatTopAttrs,
  isExpiringSoon,
  roleCapLabel,
  STAFF_CATEGORIES,
  staffTargetsAsk,
  type EffectiveRoleStatus,
} from "../lib/staffSquad";
import { ListBadge, ListPhoto } from "./Badge";
import { CompareButton } from "./CompareButton";
import { ArrowRightIcon } from "./Icons";
import { Star } from "./Star";
import { useRefreshPulse } from "../lib/useRefreshPulse";

const SELECTED_ROLE_KEY = "squad.staff.role";
const TARGET_MODE_KEY = "squad.staff.options.mode";
const TARGET_ORDER_KEY = "squad.staff.options.order";
const TARGET_ORDER_DESC_KEY = "squad.staff.options.orderDesc";
const FREE_ONLY_KEY = "squad.staff.options.free";
const PREF_ONLY_KEY = "squad.staff.options.pref";

type TargetMode = "anywhere" | "realistic";
const isTargetMode = (v: unknown): v is TargetMode => v === "anywhere" || v === "realistic";
const isStaffOrder = (v: unknown): v is StaffOptionOrder =>
  v === "score" || v === "youngest" || v === "wage" || v === "ability";
const defaultStaffOrderDesc = (o: StaffOptionOrder): boolean => o === "score" || o === "ability";
const isBool = (v: unknown): v is boolean => typeof v === "boolean";
const isNullableString = (v: unknown): v is string | null => v === null || typeof v === "string";
const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

const STATUS_LABEL: Record<EffectiveRoleStatus, string> = {
  missing: "Missing",
  thin: "Thin",
  covered: "Covered",
  over: "Over cap",
};

export function StaffSquad({
  view,
  club,
  caps,
  onCapsChange,
  onOpen,
  updating = false,
}: {
  view: StaffSquadView;
  club: ClubRow | null;
  caps: Record<string, number>;
  onCapsChange: (next: Record<string, number>) => void;
  onOpen: (uid: number) => void;
  updating?: boolean;
}) {
  const { dataVersion, money } = useApp();
  const { openStaff } = useNav();
  const [selectedRoleId, setSelectedRoleId] = useState<string | null>(() =>
    loadJson<string | null>(SELECTED_ROLE_KEY, null, isNullableString),
  );
  const [subAreaId, setSubAreaId] = useState<string | null>(null);
  const [targetMode, setTargetMode] = useState<TargetMode>(() =>
    loadJson(TARGET_MODE_KEY, "realistic", isTargetMode),
  );
  const [targetOrder, setTargetOrder] = useState<StaffOptionOrder>(() =>
    loadJson(TARGET_ORDER_KEY, "score", isStaffOrder),
  );
  const [targetOrderDesc, setTargetOrderDesc] = useState<boolean>(() =>
    loadJson(TARGET_ORDER_DESC_KEY, defaultStaffOrderDesc(loadJson(TARGET_ORDER_KEY, "score", isStaffOrder)), isBool),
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
  const [targetFetching, setTargetFetching] = useState(false);
  const [targetError, setTargetError] = useState<string | null>(null);

  const topRoles = useMemo(() => view.areas.filter((a) => a.parent_id === null), [view.areas]);

  const selectedRole: StaffAreaSummary | null = useMemo(() => {
    if (selectedRoleId) {
      const found = topRoles.find((r) => r.id === selectedRoleId);
      if (found) return found;
    }
    const fallbackId = defaultSelectedRoleId(view, caps);
    return (fallbackId ? topRoles.find((r) => r.id === fallbackId) : null) ?? topRoles[0] ?? null;
  }, [selectedRoleId, topRoles, view, caps]);

  const subAreas = useMemo(
    () => (selectedRole ? childAreas(view.areas, selectedRole.id) : []),
    [view.areas, selectedRole],
  );

  // Active area for the detail table & targets query (either a selected training focus or the top-level role itself).
  const activeArea: StaffAreaSummary | null = useMemo(() => {
    if (!selectedRole) return null;
    if (subAreaId) {
      const found = subAreas.find((s) => s.id === subAreaId);
      if (found) return found;
    }
    return selectedRole;
  }, [selectedRole, subAreaId, subAreas]);

  const activeStatus: EffectiveRoleStatus = useMemo(() => {
    if (!activeArea) return "covered";
    if (activeArea.parent_id !== null) return activeArea.status;
    return effectiveRoleStatus(activeArea, subAreas, caps[activeArea.id]);
  }, [activeArea, subAreas, caps]);

  const issues = useMemo(() => attentionRoles(view, caps), [view, caps]);
  const expiring = useMemo(() => expiringStaff(view, 12), [view]);
  const attentionTotal = issues.length + expiring.length;

  const realistic = targetMode === "realistic";
  const effectiveMaxWage = realistic ? maxWageLimit : null;
  const aboveScore = activeArea?.best_score ?? 0;

  useEffect(() => {
    if (!activeArea) return;
    let cancelled = false;
    setTargetFetching(true);
    setTargetError(null);
    api
      .staffOptions({
        area_id: activeArea.id,
        at_pa: view.at_pa,
        above: aboveScore,
        limit: 12,
        order: targetOrder,
        order_desc: targetOrderDesc,
        filters: {
          free_agents_only: freeOnly,
          realistic_rep: realistic,
          max_wage: effectiveMaxWage,
          preferred_job_only: prefOnly,
        },
      })
      .then((rows) => !cancelled && setTargets(rows))
      .catch((e) => !cancelled && setTargetError(message(e)))
      .finally(() => !cancelled && setTargetFetching(false));
    return () => {
      cancelled = true;
    };
  }, [activeArea?.id, view.at_pa, aboveScore, targetOrder, targetOrderDesc, freeOnly, realistic, effectiveMaxWage, prefOnly, dataVersion]);

  const dashRefresh = useRefreshPulse([view], !updating);
  const clubStaffRefresh = useRefreshPulse([activeArea?.id, view, money.currency, money.period], !updating);
  const targetsRefresh = useRefreshPulse(
    [targets, money.currency, money.period],
    !targetFetching && targets !== null,
  );
  const targetsUpdating = targetFetching && targets !== null;

  const chooseRole = (roleId: string) => {
    saveJson(SELECTED_ROLE_KEY, roleId);
    setSelectedRoleId(roleId);
    setSubAreaId(null);
  };

  const updateCap = (roleId: string, raw: string) => {
    const trimmed = raw.trim();
    const next = { ...caps };
    if (trimmed === "") {
      delete next[roleId];
    } else {
      const n = Number.parseInt(trimmed, 10);
      if (!Number.isFinite(n) || n <= 0) return;
      next[roleId] = Math.min(n, 50);
    }
    onCapsChange(next);
  };

  const chooseTargetMode = (m: TargetMode) => {
    saveJson(TARGET_MODE_KEY, m);
    setTargetMode(m);
  };

  const chooseTargetOrder = (next: StaffOptionOrder) => {
    const nextDesc = targetOrder === next ? !targetOrderDesc : defaultStaffOrderDesc(next);
    saveJson(TARGET_ORDER_KEY, next);
    saveJson(TARGET_ORDER_DESC_KEY, nextDesc);
    setTargetOrder(next);
    setTargetOrderDesc(nextDesc);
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

  const openTargetsInStaff = () => {
    if (!activeArea || !openStaff) return;
    const ask = staffTargetsAsk(activeArea, view.at_pa, freeOnly, realistic, effectiveMaxWage, view.club_uid, prefOnly);
    openStaff(ask.filters, ask.columns, ask.sort);
  };

  const activeCap = activeArea && activeArea.parent_id === null ? (activeArea.singleton ? 1 : (caps[activeArea.id] ?? null)) : null;
  const openSlots = activeArea && activeCap !== null ? Math.max(0, activeCap - activeArea.count) : 0;

  return (
    <div className="staff-dashboard">
      {/* Top 4-Card Overview Dashboard: 3 Departments + Staff Attention */}
      <div className="staff-dash-grid" data-updating={updating ? "true" : undefined}>
        {STAFF_CATEGORIES.map((dept) => {
          const info = departmentSummary(view, dept, caps);
          return (
            <section
              key={dept}
              className="card staff-dept-card"
              aria-label={`${dept} roles`}
              data-card-refresh={dashRefresh}
            >
              <div className="staff-card-head">
                <h3>{t(`fm:jobGroups.${dept}`, { defaultValue: dept })}</h3>
                <span className="staff-card-count">{info.staffCount} staff</span>
              </div>
              <div className="staff-role-list" role="listbox" aria-label={`${dept} roles`}>
                {info.roles.map((r) => {
                  const kids = childAreas(view.areas, r.id);
                  const status = effectiveRoleStatus(r, kids, caps[r.id]);
                  const active = selectedRole?.id === r.id;
                  const capText = roleCapLabel(r.count, r.singleton, caps[r.id]);
                  return (
                    <button
                      key={r.id}
                      type="button"
                      role="option"
                      aria-selected={active}
                      className={`staff-role-row${active ? " is-selected" : ""}`}
                      onClick={() => chooseRole(r.id)}
                    >
                      <span className={`staff-dot staff-dot-${status}`} aria-hidden="true" />
                      <span className="staff-role-row-label">{r.label}</span>
                      <span className="staff-role-row-cap">{capText}</span>
                      <span className={`staff-role-row-score staff-score-${status}`}>
                        {r.best_score !== null ? formatScore(r.best_score) : "—"}
                      </span>
                    </button>
                  );
                })}
              </div>
            </section>
          );
        })}

        <section
          className="card staff-dept-card staff-attn-card"
          aria-label="Staff attention"
          data-card-refresh={dashRefresh}
        >
          <div className="staff-card-head">
            <h3>{t("screens:squadViews.staffAttention")}</h3>
            <span className={`staff-badge ${attentionTotal > 0 ? "staff-badge-thin" : "staff-badge-covered"}`}>
              {attentionTotal > 0 ? attentionTotal : "All clear"}
            </span>
          </div>

          {attentionTotal === 0 ? (
            <p className="muted staff-attn-clear">
              All backroom roles are covered and no staff contracts expire within 12 months.
            </p>
          ) : (
            <div className="staff-attn-scroll">
              {issues.length > 0 && (
                <div className="staff-attn-group">
                  <div className="ov-sect ov-sect-first">Role gaps &amp; caps</div>
                  {issues.map(({ area, status }) => {
                    const active = selectedRole?.id === area.id;
                    return (
                      <button
                        key={area.id}
                        type="button"
                        className={`staff-attn-row${active ? " is-selected" : ""}`}
                        onClick={() => chooseRole(area.id)}
                      >
                        <span className="staff-attn-left">
                          <span className={`staff-dot staff-dot-${status}`} aria-hidden="true" />
                          <span className="staff-attn-name">{area.label}</span>
                        </span>
                        <span className={`staff-attn-meta staff-score-${status}`}>
                          {status === "missing"
                            ? roleCapLabel(area.count, area.singleton, caps[area.id])
                            : STATUS_LABEL[status]}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}

              {expiring.length > 0 && (
                <div className="staff-attn-group">
                  <div className={`ov-sect${issues.length === 0 ? " ov-sect-first" : ""}`}>
                    Expiring within 12m ({expiring.length})
                  </div>
                  {expiring.map((s) => (
                    <div key={s.uid} className="staff-attn-exp-row">
                      <div className="staff-attn-who">
                        <ListPhoto uid={s.uid} name={s.name} />
                        <button type="button" className="link-button staff-attn-link" onClick={() => onOpen(s.uid)}>
                          {s.name}
                        </button>
                        <span className="muted staff-attn-job">
                          {staffJobLabel(s.job_type) || preferredJobName(s.preferred_job) || s.department}
                        </span>
                      </div>
                      <span className="staff-expiring staff-attn-date">
                        {formatMonthYear(s.contract_expires) || "—"}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </section>
      </div>

      {/* Bottom Equal-Height Split: Current Staff (left) + Better Targets (right) */}
      {activeArea && (
        <div className="staff-split-cards">
          <section
            className="card staff-detail-card"
            aria-label={`Club staff for ${activeArea.label}`}
            data-card-refresh={clubStaffRefresh}
          >
            <div className="staff-detail-head">
              <div className="staff-detail-title-wrap">
                <div className="staff-detail-title-row">
                  <h3>{activeArea.label}</h3>
                  <span className={`staff-badge staff-badge-${activeStatus}`}>
                    {STATUS_LABEL[activeStatus]}
                  </span>
                  {activeArea.parent_id === null && (
                    <span className="staff-cap-readout">
                      {roleCapLabel(activeArea.count, activeArea.singleton, caps[activeArea.id])}
                      {openSlots > 0 ? ` · ${openSlots} open` : ""}
                    </span>
                  )}
                </div>
                <p className="muted staff-key-attrs">
                  Key attributes: {activeArea.key_attributes.map(attributeLabel).join(" · ")}
                </p>
              </div>
              {activeArea.parent_id === null && !activeArea.singleton && (
                <label className="staff-cap-edit">
                  <span className="muted">Board cap</span>
                  <input
                    type="number"
                    min={1}
                    max={50}
                    value={caps[activeArea.id] ?? ""}
                    onChange={(e) => updateCap(activeArea.id, e.target.value)}
                    placeholder="—"
                    aria-label={`Board cap for ${activeArea.label}`}
                  />
                </label>
              )}
            </div>

            {selectedRole && subAreas.length > 0 && (
              <div className="staff-sub-row" role="group" aria-label="Training focus">
                <span className="muted staff-sub-label">Training focus:</span>
                <button
                  type="button"
                  className={`staff-sub-pill${subAreaId === null ? " is-selected" : ""}`}
                  aria-pressed={subAreaId === null}
                  onClick={() => setSubAreaId(null)}
                >
                  All {selectedRole.label}
                  {selectedRole.best_score !== null && (
                    <span className="staff-sub-score">{formatScore(selectedRole.best_score)}</span>
                  )}
                </button>
                {subAreas.map((sa) => {
                  const active = subAreaId === sa.id;
                  return (
                    <button
                      key={sa.id}
                      type="button"
                      className={`staff-sub-pill${active ? " is-selected" : ""}`}
                      aria-pressed={active}
                      onClick={() => setSubAreaId(sa.id)}
                    >
                      {sa.label}
                      <span className={`staff-sub-score staff-score-${sa.status}`}>
                        {sa.best_score !== null ? formatScore(sa.best_score) : "—"}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}

            {activeArea.staff.length === 0 ? (
              <div
                className="staff-vacant data-updating-target"
                data-refresh={clubStaffRefresh}
                data-updating={updating ? "true" : undefined}
              >
                <div className="staff-vacant-box">
                  <p className="staff-vacant-title">No specialist {activeArea.label} on staff</p>
                  <p className="muted">
                    Use Better targets on the right to recruit for this open role, or browse all candidates in Staff.
                  </p>
                  {openStaff && (
                    <button type="button" className="btn staff-vacant-btn" onClick={openTargetsInStaff}>
                      Browse {activeArea.label} candidates <ArrowRightIcon />
                    </button>
                  )}
                </div>
                {activeArea.key_attributes.length > 0 && (
                  <div className="staff-vacant-attrs">
                    <span className="ov-sect ov-sect-first">What to look for</span>
                    <div className="staff-attr-chips">
                      {activeArea.key_attributes.map((k) => (
                        <span key={k} className="staff-attr-chip">
                          {attributeLabel(k)}
                        </span>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            ) : (
              <div className="staff-table-wrap data-updating-target" data-updating={updating ? "true" : undefined}>
                <table className="squad-table">
                  <thead>
                    <tr>
                      <th>Staff</th>
                      <th>Job</th>
                      <th>Key Attrs</th>
                      <th className="num">Age</th>
                      <th className="num">CA/PA</th>
                      <th className="num">{view.at_pa ? "PA score" : "Score"}</th>
                      <th className="num">Wage</th>
                      <th>Expires</th>
                    </tr>
                  </thead>
                  <tbody data-refresh={clubStaffRefresh}>
                    {activeArea.staff.map((m) => {
                      const expiringSoon = isExpiringSoon(m.contract_expires, view.game_date);
                      return (
                        <tr key={m.uid}>
                          <td className="squad-who">
                            <div className="squad-who-in">
                              <CompareButton uid={m.uid} name={m.name} kind="staff" />
                              <ListPhoto uid={m.uid} name={m.name} />
                              <ListBadge kind="nation" uid={m.nation_uid} />
                              <button type="button" className="link-button" onClick={() => onOpen(m.uid)}>
                                {m.name}
                              </button>
                            </div>
                          </td>
                          <td className="muted">
                            {staffJobLabel(m.job_type) || preferredJobName(m.preferred_job) || "—"}
                          </td>
                          <td className="staff-attrs-cell">{formatTopAttrs(m.top_attrs)}</td>
                          <td className="num">{m.age ?? "—"}</td>
                          <td className="num">
                            {m.ca != null ? (
                              <span className={`rated ${abilityBand(m.ca)}`}>{m.ca}</span>
                            ) : (
                              <span className="muted">—</span>
                            )}
                            <span className="muted">/</span>
                            {m.pa != null ? (
                              <span className={`rated ${abilityBand(m.pa)}`}>{m.pa}</span>
                            ) : (
                              <span className="muted">—</span>
                            )}
                          </td>
                          <td className="num">
                            <span className={`rated ${ratingBand(m.score)}`}>{formatScore(m.score)}</span>
                            {view.at_pa && m.score_at_pa > m.score_now && (
                              <span className="muted"> ({formatScore(m.score_now)})</span>
                            )}
                          </td>
                          <td className="num">{m.wage != null ? formatWage(m.wage, money) : "—"}</td>
                          <td className={expiringSoon ? "staff-expiring" : "muted"}>
                            {formatMonthYear(m.contract_expires) || "—"}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>

          <section
            className="card staff-detail-card"
            aria-label={`Better targets for ${activeArea.label}`}
            data-card-refresh={targetsRefresh}
          >
            <div className="staff-detail-head">
              <div className="staff-detail-title-wrap">
                <div className="staff-detail-title-row">
                  <h3>
                    Better targets{" "}
                    <span className="muted">
                      {activeArea.best_score !== null
                        ? `· beating ${formatScore(activeArea.best_score)}`
                        : "· open role"}
                    </span>
                  </h3>
                </div>
              </div>
              <div className="squad-options-head-tools">
                <div className="squad-switch" role="group" aria-label="Target scope" onKeyDown={segmentKeyDown}>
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
                        ? "Keeps staff (including free agents) within your club's realistic reputation reach and optional wage cap."
                        : "Keeps staff within realistic club reputation reach and optional wage cap."
                    }
                  >
                    Realistic
                  </button>
                </div>
                {targets !== null && targets.length > 0 && openStaff && (
                  <button type="button" className="link-button squad-see-all-head" onClick={openTargetsInStaff}>
                    See all <ArrowRightIcon />
                  </button>
                )}
              </div>
            </div>

            <div className="squad-options-bar squad-filter-bar staff-targets-bar">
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
                  <span className="muted">
                    Max wage ({CURRENCIES[money.currency].symbol}{WAGE_PERIODS[money.period].suffix})
                  </span>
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
                    aria-label={`Max wage (${WAGE_PERIODS[money.period].name.toLowerCase()})`}
                  />
                </label>
              )}
            </div>
            {wageProblem && <p className="field-error">{wageProblem}</p>}

            {targetError ? (
              <p className="field-error">{targetError}</p>
            ) : targets === null ? (
              <p className="muted" aria-live="polite">Looking…</p>
            ) : targets.length === 0 ? (
              <p className="muted data-updating-target" data-refresh={targetsRefresh} data-updating={targetsUpdating ? "true" : undefined}>
                No staff match these filters.
              </p>
            ) : (
              <div className="staff-table-wrap data-updating-target" data-updating={targetsUpdating ? "true" : undefined}>
                <table className="squad-table">
                  <thead>
                    <tr>
                      <th>Staff</th>
                      <th>Club</th>
                      <th>Job</th>
                      <th>Key Attrs</th>
                      <th className="num" aria-sort={targetOrder === "youngest" ? (targetOrderDesc ? "descending" : "ascending") : "none"}>
                        <button
                          type="button"
                          className={targetOrder === "youngest" ? "squad-sort-btn on" : "squad-sort-btn"}
                          title="Sort by age (click again to reverse)"
                          onClick={() => chooseTargetOrder("youngest")}
                        >
                          Age{targetOrder === "youngest" ? (targetOrderDesc ? " ↓" : " ↑") : ""}
                        </button>
                      </th>
                      <th className="num" aria-sort={targetOrder === "ability" ? (targetOrderDesc ? "descending" : "ascending") : "none"}>
                        <button
                          type="button"
                          className={targetOrder === "ability" ? "squad-sort-btn on" : "squad-sort-btn"}
                          title={`Sort by ${view.at_pa ? "PA" : "CA"} (click again to reverse)`}
                          onClick={() => chooseTargetOrder("ability")}
                        >
                          CA/PA{targetOrder === "ability" ? (targetOrderDesc ? " ↓" : " ↑") : ""}
                        </button>
                      </th>
                      <th className="num" aria-sort={targetOrder === "score" ? (targetOrderDesc ? "descending" : "ascending") : "none"}>
                        <button
                          type="button"
                          className={targetOrder === "score" ? "squad-sort-btn on" : "squad-sort-btn"}
                          title="Sort by score (click again to reverse)"
                          onClick={() => chooseTargetOrder("score")}
                        >
                          {view.at_pa ? "PA score" : "Score"}{targetOrder === "score" ? (targetOrderDesc ? " ↓" : " ↑") : ""}
                        </button>
                      </th>
                      <th className="num" aria-sort={targetOrder === "wage" ? (targetOrderDesc ? "descending" : "ascending") : "none"}>
                        <button
                          type="button"
                          className={targetOrder === "wage" ? "squad-sort-btn on" : "squad-sort-btn"}
                          title="Sort by wage (click again to reverse)"
                          onClick={() => chooseTargetOrder("wage")}
                        >
                          Wage{targetOrder === "wage" ? (targetOrderDesc ? " ↓" : " ↑") : ""}
                        </button>
                      </th>
                    </tr>
                  </thead>
                  <tbody data-refresh={targetsRefresh}>
                    {targets.map((r) => {
                      const diff = activeArea.best_score !== null ? r.score - activeArea.best_score : null;
                      return (
                        <tr key={r.uid}>
                          <td className="squad-who">
                            <div className="squad-who-in">
                              <CompareButton uid={r.uid} name={r.name} kind="staff" />
                              <Star uid={r.uid} name={r.name} />
                              <ListPhoto uid={r.uid} name={r.name} />
                              <ListBadge kind="nation" uid={r.nation_uid} />
                              <button type="button" className="link-button" onClick={() => onOpen(r.uid)}>
                                {r.name}
                              </button>
                            </div>
                          </td>
                          <td className="muted">
                            {r.club_uid != null ? (
                              <span className="staff-club-cell">
                                <ListBadge kind="club" uid={r.club_uid} />
                                {r.club_name}
                              </span>
                            ) : (
                              <span className="staff-free">Free agent</span>
                            )}
                          </td>
                          <td className="muted">
                            {preferredJobName(r.preferred_job) || staffJobLabel(r.job_type) || "—"}
                          </td>
                          <td className="staff-attrs-cell">{formatTopAttrs(r.top_attrs)}</td>
                          <td className="num">{r.age ?? "—"}</td>
                          <td className="num">
                            {r.ca != null ? (
                              <span className={`rated ${abilityBand(r.ca)}`}>{r.ca}</span>
                            ) : (
                              <span className="muted">—</span>
                            )}
                            <span className="muted">/</span>
                            {r.pa != null ? (
                              <span className={`rated ${abilityBand(r.pa)}`}>{r.pa}</span>
                            ) : (
                              <span className="muted">—</span>
                            )}
                          </td>
                          <td className="num">
                            <span className={`rated ${ratingBand(r.score)}`}>{formatScore(r.score)}</span>
                            {diff !== null && diff > 0 && (
                              <span className="staff-gain"> +{formatScore(diff)}</span>
                            )}
                          </td>
                          <td className="num">{r.wage != null ? formatWage(r.wage, money) : "Free"}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
