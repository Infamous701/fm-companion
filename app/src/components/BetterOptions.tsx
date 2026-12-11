import { Fragment, useEffect, useId, useState } from "react";
import type { ClubRow, OptionOrder, OptionRow, SquadView } from "../bindings";
import { ArrowRightIcon } from "./Icons";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatMonthYear } from "../lib/format";
import { CURRENCIES, formatWage } from "../lib/money";
import { useNav } from "../lib/nav";
import { loadJson, saveJson } from "../lib/persist";
import { segmentKeyDown } from "../lib/tabs";
import { abilityBand, ratingBand } from "../lib/ratings";
import { formatScore } from "../lib/roles";
import {
  CONTRACT_WINDOWS,
  emptyTargetsText,
  gapLabel,
  limitFromText,
  limitsKey,
  limitText,
  unreadBudgetNote,
  OPTION_MODES,
  ageFromText,
  FILTER_TOGGLES,
  FILTERS_KEY,
  filtersActive,
  isTargetFilters,
  NO_FILTERS,
  suggestedLimits,
  targetHint,
  targetPlayersAsk,
  TARGETS_SHOWN,
  toggleRole,
  type Limits,
  type TargetFilters,
  type OptionModeChoice,
  type Target,
} from "../lib/squad";
import { Badge, ListBadge, ListPhoto } from "./Badge";
import { CompareButton } from "./CompareButton";
import { InjuryTag } from "./InjuryTag";
import { Star } from "./Star";
import { useRefreshPulse } from "../lib/useRefreshPulse";
import { PlayerValue } from "./PlayerValue";

const MODE_KEY = "squad.options";
const ORDER_KEY = "squad.options.order";
const ORDER_DESC_KEY = "squad.options.orderDesc";
const isMode = (v: unknown): v is OptionModeChoice => v === "anywhere" || v === "realistic";
const isOrder = (v: unknown): v is OptionOrder =>
  v === "score" || v === "youngest" || v === "cheapest" || v === "wage" || v === "contract" || v === "ability";
const isBool = (v: unknown): v is boolean => typeof v === "boolean";
const defaultOrderDesc = (o: OptionOrder): boolean => o === "score" || o === "ability";
const isLimits = (v: unknown): v is Limits => {
  const o = v as Limits | null;
  const ok = (x: unknown) => x === null || (typeof x === "number" && Number.isFinite(x));
  return typeof o === "object" && o !== null && ok(o.value) && ok(o.wage);
};
const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/**
 * Players at other clubs (or free agents) who beat the slot's starter in his role (or, at a position the tactic does not
 * use, your best player there, each scored in his best role): the best anywhere, or only those
 * within the limits on value and wage (kept per club; they start at the club's balance and highest wage). Judged on
 * the screen's CA or PA view, like the rest of the squad.
 */
export function BetterOptions({
  target,
  roles = [],
  view,
  club,
  clubUnread = false,
  onOpen,
  onOpenClub,
}: {
  target: Target;
  roles?: string[];
  view: SquadView;
  club: ClubRow | null;
  /** The club's facts could not be read: the value limit has nothing to start from, and the panel says so. */
  clubUnread?: boolean;
  onOpen: (uid: number) => void;
  onOpenClub?: (uid: number) => void;
}) {
  const { money } = useApp();
  const { openPlayers } = useNav();
  const [selectedRoles, setSelectedRoles] = useState<string[]>(() => (target.role ? [target.role] : []));
  const [mode, setMode] = useState<OptionModeChoice>(() => loadJson(MODE_KEY, "anywhere", isMode));
  const [order, setOrder] = useState<OptionOrder>(() => loadJson(ORDER_KEY, "score", isOrder));
  const [orderDesc, setOrderDesc] = useState<boolean>(() =>
    loadJson(ORDER_DESC_KEY, defaultOrderDesc(loadJson(ORDER_KEY, "score", isOrder)), isBool),
  );
  const key = limitsKey(view.club_uid);
  const stored = loadJson<Limits | null>(key, null, (v): v is Limits | null => v === null || isLimits(v));
  const [edited, setEdited] = useState<Limits | null>(null);
  const defaultBudget = club?.transfer_available ?? club?.transfer_budget ?? club?.balance;
  const limits = edited ?? stored ?? suggestedLimits(defaultBudget, view.club_top_wage);
  // what is typed in a box until it is applied (Enter or leaving the box); null = show the limit as it is
  const [typed, setTyped] = useState<{ value: string | null; wage: string | null }>({ value: null, wage: null });
  // the age, contract, listing, wonderkid and injury filters, kept for every club
  const [filters, setFilters] = useState<TargetFilters>(() => {
    const loaded = loadJson(FILTERS_KEY, NO_FILTERS, isTargetFilters);
    return { ...NO_FILTERS, ...loaded, fit_only: Boolean(loaded.fit_only) };
  });
  const [typedAge, setTypedAge] = useState<{ min_age: string | null; max_age: string | null }>({ min_age: null, max_age: null });
  const [ageProblem, setAgeProblem] = useState<{ fields: ("min_age" | "max_age")[]; text: string } | null>(null);
  const [limitProblems, setLimitProblems] = useState<{ value?: string; wage?: string }>({});
  const ageErrorId = useId();
  const valueErrorId = useId();
  const wageErrorId = useId();
  const [rows, setRows] = useState<OptionRow[] | null>(null);
  const [total, setTotal] = useState<number | null>(null);
  // the list is empty only because of the filters (someone would show without them)
  const [emptyByFilters, setEmptyByFilters] = useState(false);
  const [fetching, setFetching] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const realistic = mode === "realistic";
  const maxValue = realistic ? limits.value : null;
  const maxWage = realistic ? limits.wage : null;
  const effectiveTarget: Target = {
    ...target,
    role: selectedRoles.length === 1 ? selectedRoles[0] : null,
    roles: selectedRoles,
  };
  const showRoleCol = selectedRoles.length !== 1;
  const rolesKey = selectedRoles.join("|");

  useEffect(() => {
    let cancelled = false;
    setError(null);
    setFetching(true);
    const ask = (f: TargetFilters, limit: number) =>
      api.squadOptions({
        position: target.position,
        role: effectiveTarget.role,
        roles: selectedRoles,
        above: target.bar,
        at_pa: view.at_pa,
        forecast: view.mode === "forecast",
        max_value: maxValue,
        max_wage: maxWage,
        limit,
        order,
        order_desc: orderDesc,
        filters: {
          min_age: f.min_age,
          max_age: f.max_age,
          contract_ending: f.contract_ending,
          contract_ending_months: f.contract_ending ? f.contract_ending_months : null,
          listed: false,
          transfer_listed: f.transfer_listed,
          loan_listed: f.loan_listed,
          wonderkid: f.wonderkid,
          realistic_rep: realistic,
          fit_only: f.fit_only,
        },
      });
    ask(filters, TARGETS_SHOWN)
      .then(async (page) => {
        // nobody with the filters on: are the filters the reason, or would nobody show anyway?
        // (if this second look fails, the filters are taken to be the reason, as before)
        const filtered =
          page.rows.length === 0 && filtersActive(filters)
            ? await ask(NO_FILTERS, 1).then((p) => p.rows.length > 0, () => true)
            : false;
        if (cancelled) return;
        setRows(page.rows);
        setTotal(page.total);
        setEmptyByFilters(filtered);
      })
      .catch((e) => !cancelled && setError(message(e)))
      .finally(() => !cancelled && setFetching(false));
    return () => {
      cancelled = true;
    };
  }, [target.position, rolesKey, target.bar, view.at_pa, view.mode, realistic, maxValue, maxWage, order, orderDesc, JSON.stringify(filters)]); // eslint-disable-line react-hooks/exhaustive-deps

  const optionsRefresh = useRefreshPulse([rows, money.currency, money.period], !fetching && rows !== null);
  const updating = fetching && rows !== null;

  const chooseMode = (m: OptionModeChoice) => {
    saveJson(MODE_KEY, m);
    setMode(m);
  };

  const chooseOrder = (next: OptionOrder) => {
    const nextDesc = order === next ? !orderDesc : defaultOrderDesc(next);
    saveJson(ORDER_KEY, next);
    saveJson(ORDER_DESC_KEY, nextDesc);
    setOrder(next);
    setOrderDesc(nextDesc);
  };

  const changeFilters = (next: TargetFilters) => {
    saveJson(FILTERS_KEY, next);
    setFilters(next);
  };

  const applyAge = (which: "min_age" | "max_age") => {
    const text = typedAge[which];
    if (text === null) return;
    const parsed = ageFromText(text);
    if ("err" in parsed) {
      setAgeProblem({ fields: [which], text: `${which === "min_age" ? "Age from" : "Age to"}: ${parsed.err}` });
      return;
    }
    const next = { ...filters, [which]: parsed.age };
    if (next.min_age !== null && next.max_age !== null && next.min_age > next.max_age) {
      setAgeProblem({ fields: ["min_age", "max_age"], text: "Age from is above Age to" });
      return;
    }
    setAgeProblem(null);
    changeFilters(next);
    setTypedAge((t) => ({ ...t, [which]: null }));
  };

  const ageBox = (which: "min_age" | "max_age", label: string) => {
    const invalid = ageProblem?.fields.includes(which) ?? false;
    return (
      <label className="squad-limit">
        <span>{label}</span>
        <input
          className="squad-age-box"
          aria-label={which === "min_age" ? "Age from" : "Age to"}
          aria-invalid={invalid || undefined}
          aria-describedby={invalid ? ageErrorId : undefined}
          value={typedAge[which] ?? (filters[which] === null ? "" : String(filters[which]))}
          placeholder="any"
          inputMode="numeric"
          onChange={(e) => setTypedAge((t) => ({ ...t, [which]: e.target.value }))}
          onBlur={() => applyAge(which)}
          onKeyDown={(e) => e.key === "Enter" && applyAge(which)}
        />
      </label>
    );
  };

  const apply = (which: "value" | "wage") => {
    const text = typed[which];
    if (text === null) return;
    const parsed = limitFromText(text, which, money);
    if ("err" in parsed) {
      setLimitProblems((p) => ({ ...p, [which]: `${which === "value" ? "Value" : "Wage"}: ${parsed.err}` }));
      return;
    }
    setLimitProblems((p) => ({ ...p, [which]: undefined }));
    const next = { ...limits, [which]: parsed.pounds };
    setEdited(next);
    saveJson(key, next);
    setTyped((t) => ({ ...t, [which]: null }));
  };

  const box = (which: "value" | "wage", label: string) => {
    const err = limitProblems[which];
    const errId = which === "value" ? valueErrorId : wageErrorId;
    return (
      <label className="squad-limit">
        <span>{label}</span>
        <input
          value={typed[which] ?? limitText(limits[which], which, money)}
          placeholder="no limit"
          inputMode="text"
          aria-invalid={err ? true : undefined}
          aria-describedby={err ? errId : undefined}
          onChange={(e) => setTyped((t) => ({ ...t, [which]: e.target.value }))}
          onBlur={() => apply(which)}
          onKeyDown={(e) => e.key === "Enter" && apply(which)}
        />
      </label>
    );
  };

  return (
    <section
      className="card squad-depth squad-options"
      aria-label={`Transfer targets at ${target.position}`}
      data-card-refresh={optionsRefresh}
    >
      <div className="squad-depth-head">
        <h3>
          Transfer Targets <span className="muted">· {target.position}</span>
        </h3>
        <div className="squad-options-head-tools">
          <div className="squad-switch" role="group" aria-label="Which players" onKeyDown={segmentKeyDown}>
            {OPTION_MODES.map((o) => (
              <button key={o.value} type="button" aria-pressed={mode === o.value} onClick={() => chooseMode(o.value)}>
                {o.label}
              </button>
            ))}
          </div>
          {rows !== null && rows.length > 0 && openPlayers && (
            <button
              type="button"
              className="link-button squad-see-all-head"
              onClick={() => {
                const ask = targetPlayersAsk(effectiveTarget, realistic, limits, filters, view.at_pa, view, view.mode === "forecast");
                openPlayers(ask.filters, ask.columns);
              }}
            >
              See all{total !== null ? ` (${total > 1000 ? "1,000+" : total})` : ""} <ArrowRightIcon />
            </button>
          )}
        </div>
      </div>
      <p className="muted squad-options-hint">{targetHint(effectiveTarget, view.at_pa, view.mode)}</p>
      {roles.length > 0 && (
        <div className="squad-options-roles" role="group" aria-label={`Roles at ${target.position}`}>
          <span className="squad-roles-label">Roles</span>
          <div className="squad-toggles">
            <button
              type="button"
              className="squad-toggle"
              aria-pressed={selectedRoles.length === 0}
              title="Match any role at this position (each player scored in his best role)"
              onClick={() => setSelectedRoles([])}
            >
              Any
            </button>
            {roles.map((r) => (
              <button
                key={r}
                type="button"
                className="squad-toggle"
                aria-pressed={selectedRoles.includes(r)}
                onClick={() => setSelectedRoles((cur) => toggleRole(cur, r))}
              >
                {r}
              </button>
            ))}
          </div>
        </div>
      )}
      <div className="squad-options-bar squad-filter-bar">
        {ageBox("min_age", "Age")}
        {ageBox("max_age", "–")}
        <div className="squad-toggles" role="group" aria-label="Filters">
          {FILTER_TOGGLES.map((t) => (
            <Fragment key={t.key}>
              <button
                type="button"
                className="squad-toggle"
                aria-pressed={filters[t.key]}
                title={t.hint}
                onClick={() => changeFilters({ ...filters, [t.key]: !filters[t.key] })}
              >
                {t.label}
              </button>
              {t.key === "contract_ending" && filters.contract_ending && (
                <span className="squad-contract-win" role="radiogroup" aria-label="Contract ending within">
                  {CONTRACT_WINDOWS.map((w) => (
                    <button
                      key={w.months}
                      type="button"
                      role="radio"
                      aria-checked={filters.contract_ending_months === w.months}
                      onClick={() => changeFilters({ ...filters, contract_ending_months: w.months })}
                    >
                      {w.label}
                    </button>
                  ))}
                </span>
              )}
            </Fragment>
          ))}
          {filtersActive(filters) && (
            <button
              type="button"
              className="link-button squad-filter-reset"
              onClick={() => {
                changeFilters(NO_FILTERS);
                setTypedAge({ min_age: null, max_age: null });
                setAgeProblem(null);
              }}
            >
              Reset
            </button>
          )}
        </div>
        {realistic && (
          <div className="squad-limits">
            {box("value", `Value up to (${CURRENCIES[money.currency].symbol})`)}
            {box("wage", `Wage up to (${CURRENCIES[money.currency].symbol}${money.period === "week" ? "/wk" : money.period === "month" ? "/mo" : "/yr"})`)}
          </div>
        )}
        {realistic && unreadBudgetNote(clubUnread, limits) && <p className="muted squad-limits-note">{unreadBudgetNote(clubUnread, limits)}</p>}
      </div>
      {ageProblem && (
        <p id={ageErrorId} className="field-error" role="alert">
          {ageProblem.text}
        </p>
      )}
      {realistic && limitProblems.value && (
        <p id={valueErrorId} className="field-error" role="alert">
          {limitProblems.value}
        </p>
      )}
      {realistic && limitProblems.wage && (
        <p id={wageErrorId} className="field-error" role="alert">
          {limitProblems.wage}
        </p>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      {rows === null && !error && (
        <p className="muted" aria-live="polite">
          Looking…
        </p>
      )}
      {rows !== null && rows.length === 0 && !error && (
        <p className="muted data-updating-target" data-refresh={optionsRefresh} data-updating={updating ? "true" : undefined}>
          {emptyTargetsText({ filtered: emptyByFilters, target: effectiveTarget, realistic })}
        </p>
      )}
      {rows !== null && rows.length > 0 && (
        <div className="squad-table-scroll data-updating-target" data-updating={updating ? "true" : undefined}>
        <table className="squad-table squad-options-table">
          <thead>
            <tr>
              <th>Player</th>
              <th>Club</th>
              {showRoleCol && <th>Role</th>}
              <th className="num" aria-sort={order === "youngest" ? (orderDesc ? "descending" : "ascending") : "none"}>
                <button
                  type="button"
                  className={order === "youngest" ? "squad-sort-btn on" : "squad-sort-btn"}
                  title="Sort by age (click again to reverse)"
                  onClick={() => chooseOrder("youngest")}
                >
                  Age{order === "youngest" ? (orderDesc ? " ↓" : " ↑") : ""}
                </button>
              </th>
              <th className="num" aria-sort={order === "cheapest" ? (orderDesc ? "descending" : "ascending") : "none"}>
                <button
                  type="button"
                  className={order === "cheapest" ? "squad-sort-btn on" : "squad-sort-btn"}
                  title="Sort by value (click again to reverse)"
                  onClick={() => chooseOrder("cheapest")}
                >
                  Value{order === "cheapest" ? (orderDesc ? " ↓" : " ↑") : ""}
                </button>
              </th>
              <th className="num" aria-sort={order === "wage" ? (orderDesc ? "descending" : "ascending") : "none"}>
                <button
                  type="button"
                  className={order === "wage" ? "squad-sort-btn on" : "squad-sort-btn"}
                  title="Sort by wage (click again to reverse)"
                  onClick={() => chooseOrder("wage")}
                >
                  Wage{order === "wage" ? (orderDesc ? " ↓" : " ↑") : ""}
                </button>
              </th>
              <th className="squad-contract" aria-sort={order === "contract" ? (orderDesc ? "descending" : "ascending") : "none"}>
                <button
                  type="button"
                  className={order === "contract" ? "squad-sort-btn on" : "squad-sort-btn"}
                  title="Sort by contract expiry (click again to reverse)"
                  onClick={() => chooseOrder("contract")}
                >
                  Contract{order === "contract" ? (orderDesc ? " ↓" : " ↑") : ""}
                </button>
              </th>
              <th className="num" aria-sort={order === "ability" ? (orderDesc ? "descending" : "ascending") : "none"}>
                <button
                  type="button"
                  className={order === "ability" ? "squad-sort-btn on" : "squad-sort-btn"}
                  title={`Sort by ${view.mode === "forecast" ? "3Y Forecast" : view.at_pa ? "PA" : "CA"} (click again to reverse)`}
                  onClick={() => chooseOrder("ability")}
                >
                  {view.mode === "forecast" ? "3Y" : view.at_pa ? "PA" : "CA"}
                  {order === "ability" ? (orderDesc ? " ↓" : " ↑") : ""}
                </button>
              </th>
              <th className="num" aria-sort={order === "score" ? (orderDesc ? "descending" : "ascending") : "none"}>
                <button
                  type="button"
                  className={order === "score" ? "squad-sort-btn on" : "squad-sort-btn"}
                  title="Sort by role rating (click again to reverse)"
                  onClick={() => chooseOrder("score")}
                >
                  Role Rating{order === "score" ? (orderDesc ? " ↓" : " ↑") : ""}
                </button>
              </th>
            </tr>
          </thead>
          <tbody data-refresh={optionsRefresh}>
            {rows.map((r) => (
              <tr key={r.uid} data-dim={r.injury === "injured" || undefined}>
                <td className="squad-who">
                  <div className="squad-who-in">
                    <CompareButton uid={r.uid} name={r.name} kind="player" />
                    <Star uid={r.uid} name={r.name} />
                    <ListPhoto uid={r.uid} name={r.name} />
                    <ListBadge kind="nation" uid={r.nation_uid} />
                    <button type="button" className="link-button" onClick={() => onOpen(r.uid)}>
                      {r.name}
                    </button>
                    <InjuryTag facts={r} />
                  </div>
                </td>
                <td className="squad-club-cell">
                  {r.club_uid === null ? (
                    <span className="muted">Free agent</span>
                  ) : (
                    <span className="squad-club-in">
                      <Badge kind="club" uid={r.club_uid} className="squad-club-pic" />
                      {onOpenClub ? (
                        <button
                          type="button"
                          className="link-button squad-club-name"
                          onClick={() => onOpenClub(r.club_uid!)}
                        >
                          {r.club_name}
                        </button>
                      ) : (
                        <span className="squad-club-name">{r.club_name}</span>
                      )}
                    </span>
                  )}
                </td>
                {showRoleCol && <td className="squad-role">{r.role}</td>}
                <td className="num squad-age">{r.age ?? ""}</td>
                <td className="num squad-age"><PlayerValue value={r.value} estimate={r.value_estimate} ca={r.ability} /></td>
                <td className="num squad-age">{r.wage === null ? "" : formatWage(r.wage, money)}</td>
                <td className="squad-contract">{r.contract_expires ? formatMonthYear(r.contract_expires) : ""}</td>
                <td className={`num rated ${abilityBand(r.ability)}`}>{r.ability}</td>
                <td className={`num rated ${ratingBand(r.score)}`}>
                  {formatScore(r.score)} <span className="squad-gap">{gapLabel(r.score, target.bar)}</span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
      )}
    </section>
  );
}
