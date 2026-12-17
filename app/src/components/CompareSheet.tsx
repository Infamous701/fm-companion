import { useContext, useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import type { PlayerProfile, StaffProfile } from "../bindings";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import type { AttrView } from "../lib/atPa";
import {
  baselineDiff,
  bestIndexes,
  isSortable,
  MIN_COMPARE,
  moveToFirst,
  nextSort,
  orderBy,
  playerSections,
  staffSections,
  type CompareRow,
  type CompareSection,
  type Formatters,
  type RowSort,
  type SortDir,
  worstIndexes,
} from "../lib/compare";
import { useApp } from "../lib/context";
import { WAGE_PERIODS, formatMoney, formatWage } from "../lib/money";
import { abilityBand, isTopRating, positionGroup, ratingBand } from "../lib/ratings";
import { formatScore } from "../lib/roles";
import { radioGroupKeyDown } from "../lib/tabs";
import { staffJobLabel } from "../lib/jobs";
import { computeRadar } from "../lib/radar";
import { AttributeRadar, type RadarSeries, type RadarVariant } from "./AttributeRadar";
import { Badge, ListPhoto } from "./Badge";
import { DrawerSlot } from "./Drawer";
import { loadJson, saveJson } from "../lib/persist";
import { CheckIcon, ChevronDownIcon, CloseIcon, PinIcon } from "./Icons";
import { GenderMark } from "./GenderMark";
import { Star } from "./Star";
import { useRefreshPulse } from "../lib/useRefreshPulse";

const isOpenMap = (v: unknown): v is Record<string, boolean> => typeof v === "object" && v !== null && !Array.isArray(v) && Object.values(v).every((x) => typeof x === "boolean");

type Kind = "player" | "staff";
type Loaded = PlayerProfile | StaffProfile;

/**
 * Two to five people side by side: their summary, best roles, attributes and positions (players) or attribute groups
 * (staff), a column each, with the best in every row highlighted. Built from the profiles the screens already read.
 * A column's cross takes that person out (two must stay); a name opens that person's own profile.
 */
export function CompareSheet({
  kind,
  uids,
  onClose,
  onOpen,
  onRemoved,
}: {
  kind: Kind;
  uids: number[];
  onClose: () => void;
  onOpen: (uid: number) => void;
  /** Someone was taken out with their cross (the compare tray follows). */
  onRemoved?: (uid: number) => void;
}) {
  const { t } = useTranslation("screens");
  const { money, dataVersion } = useApp();
  const slot = useContext(DrawerSlot);
  const [ids, setIds] = useState<number[]>(uids);
  const uidsKey = uids.join(",");
  useEffect(() => {
    setIds(uids);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [uidsKey]);
  // today's attributes (and roles for players), 3-year forecast (players), or at PA (kept; separate from the profile's switch)
  const [attrView, setAttrView] = useState<AttrView>(() =>
    loadJson<AttrView>("compare.attrView", "now", (v): v is AttrView => v === "now" || v === "forecast" || v === "pa"),
  );
  const activeView: AttrView = kind === "staff" && attrView === "forecast" ? "now" : attrView;
  const pickAttrView = (v: AttrView) => {
    setAttrView(v);
    saveJson("compare.attrView", v);
  };
  const [vsBaseline, setVsBaseline] = useState<boolean>(() =>
    loadJson<boolean>("compare.vsBaseline", false, (v): v is boolean => typeof v === "boolean"),
  );
  const toggleVsBaseline = () => {
    setVsBaseline((prev) => {
      const next = !prev;
      saveJson("compare.vsBaseline", next);
      return next;
    });
  };
  const [profiles, setProfiles] = useState<Map<number, Loaded | null>>(new Map());
  const [error, setError] = useState<string | null>(null);
  const [retrySeq, setRetrySeq] = useState(0);
  // which sections the person opened or folded away, remembered (a section not in it starts as its own default)
  const [open, setOpen] = useState<Record<string, boolean>>(() => loadJson(`compare.${kind}.open`, {}, isOpenMap));
  const [hiddenRadar, setHiddenRadar] = useState<Set<string>>(() => new Set());
  const toggleRadarSeries = (id: string) => {
    setHiddenRadar((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };
  const toggle = (title: string, isOpen: boolean) => {
    const next = { ...open, [title]: !isOpen };
    setOpen(next);
    saveJson(`compare.${kind}.open`, next);
  };

  // read every person's profile again after a scan, or when the list of people changes
  useEffect(() => {
    let cancelled = false;
    setError(null);
    Promise.all(ids.map(async (uid) => [uid, kind === "player" ? await api.playerProfile(uid) : await api.staffProfile(uid)] as const))
      .then((pairs) => !cancelled && setProfiles(new Map(pairs)))
      .catch((e) => !cancelled && setError(e instanceof Error ? e.message : String(e)));
    return () => {
      cancelled = true;
    };
  }, [ids, kind, dataVersion, retrySeq]);

  const loaded = ids.map((id) => profiles.get(id));
  const ready = loaded.every((p) => p !== undefined);
  const present = loaded.filter((p): p is Loaded => !!p);
  const fmt: Formatters = useMemo(
    () => ({
      money: (p) => formatMoney(p, money),
      wage: (w) => `${formatWage(w, money)}${WAGE_PERIODS[money.period].suffix}`,
    }),
    [money],
  );
  // the sections for people in a given order (the rows' numbers decide how a row's label orders the people)
  const build = (list: Loaded[]) => (kind === "player" ? playerSections(list as PlayerProfile[], fmt, activeView) : staffSections(list as StaffProfile[], fmt, activeView === "pa"));
  const [sort, setSort] = useState<RowSort | null>(null);
  const { people, sections } = useMemo(() => {
    if (!ready || present.length < MIN_COMPARE) return { people: present, sections: [] as CompareSection[] };
    const plain = build(present);
    const by = sort ? plain.flatMap((s) => s.rows).find((r) => r.key === sort.key) : undefined;
    if (!sort || !by) return { people: present, sections: plain };
    const ordered = orderBy(by.values, sort.dir).map((i) => present[i]);
    return { people: ordered, sections: build(ordered) };
    // present is rebuilt from profiles and ids, which are what changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [profiles, ids, kind, fmt, ready, sort, activeView]);
  const rowsRefresh = useRefreshPulse([activeView, vsBaseline, ids.join(","), sort?.key, sort?.dir], ready);
  const radarRefresh = useRefreshPulse([activeView, ids.join(",")], ready);

  const remove = (uid: number) => {
    onRemoved?.(uid);
    const next = ids.filter((i) => i !== uid);
    if (next.length < MIN_COMPARE) onClose();
    else setIds(next);
  };

  const makeBaseline = (uid: number) => {
    setSort(null);
    setIds((cur) => moveToFirst(cur, uid));
    if (!vsBaseline) {
      setVsBaseline(true);
      saveJson("compare.vsBaseline", true);
    }
  };

  if (error) {
    return (
      <section className="card problem" role="alert">
        <p>The comparison could not be read: {error}</p>
        <button type="button" className="btn" onClick={() => setRetrySeq((n) => n + 1)}>
          Try again
        </button>
      </section>
    );
  }
  if (!ready) return <p className="muted">Loading…</p>;
  if (present.length < MIN_COMPARE) return <p className="muted">Someone is no longer in the database, so there is nothing to compare.</p>;

  // what sits in the drawer's top bar: the title, a hint and the reset of the order
  const toolbar = (
    <>
      <h2 className="cmp-bar-title">Compare {kind === "player" ? "players" : "staff"}</h2>
      <span className="muted small cmp-hint">
        {people.length >= 3 ? "Best highlighted, worst marked." : "Best highlighted."} Click a row to order the people by it.
      </span>
      {sort && (
        <button className="link-button" onClick={() => setSort(null)}>
          Reset order
        </button>
      )}
    </>
  );

  return (
    <div className="cmp" data-cols={present.length} style={{ ["--cols" as string]: present.length }}>
      {/* the title, the hint and the reset go in the drawer's top bar */}
      {slot ? createPortal(toolbar, slot) : <div className="cmp-bar">{toolbar}</div>}
      <div className="cmp-head">
        {/* the CA | Forecast | PA switch sits in the corner, at the start of the rows it changes */}
        <div className="cmp-corner">
          <button
            type="button"
            className={`btn cmp-baseline-toggle${vsBaseline ? " primary" : ""}`}
            aria-pressed={vsBaseline}
            onClick={toggleVsBaseline}
            title="Show +/− differences relative to the first column. Click the pin on any person to make them the baseline."
          >
            {t("profile.vsBaseline")}
          </button>
          <div className="seg" role="radiogroup" aria-label="Attributes as of" onKeyDown={radioGroupKeyDown}>
            <button
              type="button"
              role="radio"
              className={activeView === "now" ? "on" : undefined}
              aria-checked={activeView === "now"}
              tabIndex={activeView === "now" ? 0 : -1}
              title="Current ability: attributes as they are now"
              onClick={() => pickAttrView("now")}
            >
              {t("squad.ca")}
            </button>
            {kind === "player" && (
              <button
                type="button"
                role="radio"
                className={activeView === "forecast" ? "on" : undefined}
                aria-checked={activeView === "forecast"}
                tabIndex={activeView === "forecast" ? 0 : -1}
                title="3-year forecast: expected attributes and roles in 3 years (players with no forecast stay as they are now)"
                onClick={() => pickAttrView("forecast")}
              >
                {t("squad.forecast")}
              </button>
            )}
            <button
              type="button"
              role="radio"
              className={activeView === "pa" ? "on" : undefined}
              aria-checked={activeView === "pa"}
              tabIndex={activeView === "pa" ? 0 : -1}
              title={
                kind === "player"
                  ? "Potential ability: attributes and roles as projected if each player reaches their PA (a ceiling, not a forecast; players with no projection stay as they are now)"
                  : "Potential ability: attributes and jobs as projected if each staff member reaches their PA (those with no projection stay as they are now)"
              }
              onClick={() => pickAttrView("pa")}
            >
              {t("squad.pa")}
            </button>
          </div>
        </div>
        {people.map((p, idx) => {
          const c = p.person.contract;
          const role = kind === "player" ? (p as PlayerProfile).best_position : c?.job_type != null ? staffJobLabel(c.job_type) : null;
          return (
            <div className={`cmp-person${idx === 0 && vsBaseline ? " is-baseline" : ""}`} key={p.person.uid}>
              {idx === 0 && vsBaseline && (
                <button
                  type="button"
                  className="cmp-base-tag"
                  onClick={toggleVsBaseline}
                  title="Unpin baseline (turn off vs. Baseline)"
                  aria-label={`Unpin ${p.person.name} as baseline`}
                >
                  {t("compare.baseline")} ×
                </button>
              )}
              <button className="btn quiet icon cmp-remove" onClick={() => remove(p.person.uid)} aria-label={`Take ${p.person.name} out of the comparison`} title="Take out of the comparison">
                <CloseIcon />
              </button>
              {/* a row each: photo, name, club with its badge, role */}
              <ListPhoto uid={p.person.uid} name={p.person.name} />
              <span className="cmp-namerow">
                {idx === 0 && vsBaseline ? (
                  <button
                    type="button"
                    className="btn quiet icon cmp-pin pinned"
                    onClick={toggleVsBaseline}
                    aria-label={`Unpin ${p.person.name} as baseline`}
                    title="Unpin baseline (turn off vs. Baseline)"
                  >
                    <PinIcon filled />
                  </button>
                ) : (
                  <button
                    type="button"
                    className="btn quiet icon cmp-pin"
                    onClick={() => makeBaseline(p.person.uid)}
                    aria-label={`Set ${p.person.name} as baseline`}
                    title={idx === 0 ? "Compare against this person" : "Move to first column and compare against this person"}
                  >
                    <PinIcon />
                  </button>
                )}
                <Star uid={p.person.uid} name={p.person.name} />
                <button className="link-button cmp-name" onClick={() => onOpen(p.person.uid)} title={`Open ${p.person.name}'s profile`}>
                  {p.person.name}
                </button>
                <GenderMark isFemale={p.person.is_female} />
              </span>
              <span className="muted small cmp-club" title={c?.club ?? "No club"}>
                <Badge kind="club" uid={c?.club_uid} name={c?.club} className="pic-inline" />
                <span className="cmp-club-name">{c?.club ?? "No club"}</span>
              </span>
              {kind === "player" && role ? (
                <span className={`pos ${positionGroup(role)}`}>{role}</span>
              ) : (
                <span className="muted small cmp-role">{role ?? "—"}</span>
              )}
            </div>
          );
        })}
      </div>
      {kind === "player" && (() => {
        const players = people as PlayerProfile[];
        const isGk = players.every((p) => p.best_position === "GK");
        const variants: RadarVariant[] = ["cmp-0", "cmp-1", "cmp-2", "cmp-3", "cmp-4"];
        const computed = players.map((p) => {
          const map = new Map(p.attributes.map((a) => [a.name, a.value]));
          const proj = activeView === "forecast" ? p.at_forecast : activeView === "pa" ? p.at_pa : null;
          if (proj) {
            for (const a of proj.attributes) map.set(a.name, a.value);
          }
          return computeRadar(map, isGk);
        });
        const baseAxes = computed[0];
        if (!baseAxes || baseAxes.length < 3) return null;
        const radarSeries: RadarSeries[] = players.map((p, idx) => ({
          id: String(p.person.uid),
          label: p.person.name,
          values: computed[idx].map((a) => a.value),
          variant: variants[idx % variants.length],
        }));
        const radarAxes = baseAxes.map((a, i) => ({
          key: a.key,
          label: a.label,
          tip: `${a.label} — ${players.map((p, idx) => `${p.person.name} ${computed[idx][i].value.toFixed(1)}`).join(" · ")}`,
        }));
        const chartOpen = open["Attribute shape"] ?? true;
        return (
          <section className="cmp-section">
            <h3 className="cmp-title">
              <button
                className="cmp-fold"
                aria-expanded={chartOpen}
                onClick={() => toggle("Attribute shape", chartOpen)}
                title={chartOpen ? "Fold away" : "Show"}
              >
                <span className={chartOpen ? "cmp-chevron" : "cmp-chevron folded"}>
                  <ChevronDownIcon />
                </span>
                Attribute shape
              </button>
            </h3>
            {chartOpen && (
              <div className="cmp-radar-body" data-refresh={radarRefresh}>
                <AttributeRadar
                  axes={radarAxes}
                  series={radarSeries}
                  showLegend
                  legendPosition="side"
                  hiddenIds={hiddenRadar}
                  onToggleSeries={toggleRadarSeries}
                />
              </div>
            )}
          </section>
        );
      })()}
      {sections.map((s) => {
        const isOpen = open[s.title] ?? !s.collapsed;
        return (
          <section className="cmp-section" key={s.title}>
            <h3 className="cmp-title">
              <button className="cmp-fold" aria-expanded={isOpen} onClick={() => toggle(s.title, isOpen)} title={isOpen ? "Fold away" : "Show"}>
                <span className={isOpen ? "cmp-chevron" : "cmp-chevron folded"}>
                  <ChevronDownIcon />
                </span>
                {s.title}
                {!isOpen && <span className="cmp-count">{s.rows.length}</span>}
              </button>
            </h3>
            {isOpen && (
              <div className="cmp-rows" data-refresh={rowsRefresh}>
                {s.rows.map((r) => (
                  <Row
                    key={r.key}
                    row={r}
                    vsBaseline={vsBaseline}
                    dir={sort?.key === r.key ? sort.dir : null}
                    onSort={() => setSort(nextSort(sort, r.key))}
                  />
                ))}
              </div>
            )}
          </section>
        );
      })}
    </div>
  );
}

function Row({ row, vsBaseline, dir, onSort }: { row: CompareRow; vsBaseline: boolean; dir: SortDir | null; onSort: () => void }) {
  const best = new Set(row.bestAt ?? (row.judge ? bestIndexes(row.values) : []));
  // the worst is marked in judged rows only (not the role rows: a role someone is not good at is not a weakness)
  const worst = new Set(row.judge ? worstIndexes(row.values) : []);
  const isRoleOrJob =
    row.key === "best_role" || row.key.startsWith("role_") || row.key === "best_job" || row.key.startsWith("job_");
  const isPosRow = row.key.startsWith("pos.");
  const labelNode = isPosRow ? <span className={`pos ${positionGroup(row.label)}`}>{row.label}</span> : row.label;
  const showDiff = vsBaseline && (row.judge || isRoleOrJob);
  const baseVal = row.values[0] ?? null;
  return (
    <div className={row.shared ? "cmp-row shared" : "cmp-row"} title={row.shared ? "Everyone compared has this trait" : undefined}>
      {isSortable(row) ? (
        <button
          className={dir ? "cmp-label sortable on" : "cmp-label sortable"}
          onClick={onSort}
          aria-label={`Order by ${row.label}${dir ? (dir === "desc" ? ", highest first" : ", lowest first") : ""}`}
          title={dir === "desc" ? "Highest first: click for lowest first" : dir === "asc" ? "Lowest first: click for the original order" : "Order the people by this row"}
        >
          {labelNode}
          {dir && <span className="cmp-sort" aria-hidden="true">{dir === "desc" ? "↓" : "↑"}</span>}
        </button>
      ) : (
        <div className="cmp-label">{labelNode}</div>
      )}
      {row.text.map((t, i) => {
        const v = row.values[i];
        const band = v !== null && row.scale ? (row.scale === "ability" ? abilityBand(v) : ratingBand(v)) : null;
        const scoreSuffix = isRoleOrJob && t !== null && v !== null ? ` ${formatScore(v)}` : null;
        const roleLabel = scoreSuffix && t && t.endsWith(scoreSuffix) ? t.slice(0, -scoreSuffix.length) : null;
        const diff = showDiff && i > 0 ? baselineDiff(v, baseVal) : null;
        const cellClass = `${best.has(i) ? "cmp-cell best" : worst.has(i) ? "cmp-cell worst" : "cmp-cell"}${roleLabel ? " cmp-cell-role" : ""}`;
        const cellTitle = worst.has(i) ? "The lowest in this row" : roleLabel && t ? t : undefined;
        const inner = row.check ? (
          t !== null && (
            <span className="cmp-check" role="img" aria-label="Has this trait">
              <CheckIcon />
            </span>
          )
        ) : t === null ? (
          <span className="muted">—</span>
        ) : roleLabel && v !== null ? (
          <span className="cmp-role-cell">
            <span className="cmp-role-name">{roleLabel}</span>
            <span className={`cmp-role-score rated ${ratingBand(v)}`}>{formatScore(v)}</span>
          </span>
        ) : row.key === "position" ? (
          <span className={`pos ${positionGroup(t)}`}>{t}</span>
        ) : band ? (
          <span className={`rated ${band}${row.scale === "rating" && v !== null && isTopRating(v) ? " top" : ""}`}>{t}</span>
        ) : (
          t
        );
        if (showDiff && i > 0) {
          return (
            <div key={i} className={`cmp-cell-wrap${roleLabel ? " cmp-cell-wrap-role" : ""}`}>
              <div className={cellClass} title={cellTitle}>
                {inner}
              </div>
              <span className={`cmp-diff${diff ? ` ${diff.sign}` : ""}`} aria-hidden={!diff}>
                {diff ? diff.text : ""}
              </span>
            </div>
          );
        }
        return (
          <div key={i} className={cellClass} title={cellTitle}>
            {inner}
          </div>
        );
      })}
    </div>
  );
}
