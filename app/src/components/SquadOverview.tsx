import type { AreaAvailability, OverviewPlayer, SquadOverview as SquadOverviewData, SquadView } from "../bindings";
import { InjurySwitch } from "./InjurySwitch";
import { ShapeSwitch } from "./ShapeSwitch";
import { FormationPreviewCard } from "./FormationPreviewCard";
import { InjuryTag } from "./InjuryTag";
import { ListPhoto } from "./Badge";
import { CompareButton } from "./CompareButton";
import { OverviewFinancesSkeleton, OverviewInjuriesSkeleton, OverviewPitchSkeleton, SkeletonLines } from "./SquadSkeletons";
import { Star } from "./Star";
import { useApp } from "../lib/context";
import { formatMonthYear } from "../lib/format";
import { outFor } from "../lib/injury";
import { formatMoney, formatWage, WAGE_PERIODS } from "../lib/money";
import { useTranslation } from "../i18n";
import { useNav } from "../lib/nav";
import {
  type BestXiLoad,
  judgedAbility,
  youthTeamText,
  judgedAbilityTitle,
  appsText,
  bestXiDiffRows,
  isRanked,
  performersSeason,
  performersSeeAll,
  bestXiUids,
  bucketWidths,
  contractsSeeAll,
  dayMonth,
  injuredInXiText,
  injuriesSeeAll,
  areaRows,
  injuryCounts,
  injurySummary,
  overviewEmptyText,
  pickedAverage,
  pickedUids,
  replacements,
  splitInjuries,
  teamTag,
  transferBudget,
  youthSeeAll,
  wageRoom,
  payroll,
  pickShape,
  shapeCaption,
  shapeHeading,
  type BestXiInjured,
  type BestXiShape,
} from "../lib/overview";
import { abilityBand, matchRating, matchRatingBand, ratingBand } from "../lib/ratings";
import { formatScore } from "../lib/roles";
import type { SquadViewChoice } from "../lib/squad";
import { useRefreshPulse } from "../lib/useRefreshPulse";

export type { BestXiLoad } from "../lib/overview";

/**
 * The Squad screen's Overview tab: five cards on one screen. Best XI (Squad Analysis's best formation with the default
 * options, the `All | Fit only` switch, compared with FM's picked XI), Finances & Contracts, Injuries, Best Youth, and
 * Top Performers (the season's competitive statistics, read from the game's statistics file). Every name opens the profile in the drawer; each card loads
 * and fails on its own, with a "Try again" button.
 */
export function SquadOverview({
  view,
  overview,
  overviewError,
  onRetryOverview,
  bestXi,
  onRetryBestXi,
  injured,
  onInjured,
  shape,
  onShape,
  mode,
  balance,
  onOpen,
  onAnalysis,
}: {
  view: SquadView;
  overview: SquadOverviewData | null;
  overviewError: string | null;
  onRetryOverview: () => void;
  bestXi: BestXiLoad;
  onRetryBestXi: () => void;
  injured: BestXiInjured;
  onInjured: (v: BestXiInjured) => void;
  shape: BestXiShape;
  onShape: (v: BestXiShape) => void;
  mode: SquadViewChoice;
  balance: number | null;
  onOpen: (uid: number) => void;
  onAnalysis: () => void;
}) {
  const { t } = useTranslation("screens");
  const { openPlayers } = useNav();
  const picked = pickedUids(view);
  // the Injuries card marks who is in the app's best XI, whatever the formation card shows
  const best = bestXi.state === "ready" ? bestXi.xi.best : null;
  const bestUids = bestXiUids(best);
  const data = overview ?? null;
  const dataBody = (render: (o: SquadOverviewData) => React.ReactNode, skeleton: React.ReactNode = <SkeletonLines rows={6} cols={3} />) =>
    overviewError !== null ? (
      <CardProblem message={overviewError} onRetry={onRetryOverview} />
    ) : data === null ? (
      skeleton
    ) : (
      render(data)
    );

  return (
    <div className="ov-grid">
      <BestXiCard
        view={view}
        load={bestXi}
        onRetry={onRetryBestXi}
        injured={injured}
        onInjured={onInjured}
        shape={shape}
        onShape={onShape}
        injuredOut={data ? injuryCounts(data.injuries, picked).out : null}
        onOpen={onOpen}
        onAnalysis={onAnalysis}
      />
      <FinancesCard
        mode={mode}
        ready={data !== null && overviewError === null}
        body={(render) => dataBody(render, <OverviewFinancesSkeleton />)}
        balance={balance}
        picked={picked}
        onOpen={onOpen}
      />
      <section className="card ov-card ov-inj" aria-label="Injuries">
        <div className="ov-head">
          <h3>{t("squadViews.overviewInjuries")}</h3>
          <span className="ov-sub">every team</span>
          {data && openPlayers && (
            <button
              type="button"
              className="link-button ov-go"
              onClick={() => {
                const ask = injuriesSeeAll(data.club_uid);
                openPlayers(ask.filters, ask.columns, ask.sort);
              }}
            >
              See all →
            </button>
          )}
        </div>
        {dataBody(
          (o) => (
            <InjuriesBody
              rows={o.injuries}
              areas={o.availability}
              picked={picked}
              best={bestUids}
              onOpen={onOpen}
            />
          ),
          <OverviewInjuriesSkeleton />,
        )}
      </section>
      <YouthCard mode={mode} data={data} body={dataBody} onOpen={onOpen} />
      <PerformersCard data={data} body={dataBody} onOpen={onOpen} />
    </div>
  );
}

function CardProblem({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="ov-problem" role="alert">
      <p>{message}</p>
      <button type="button" className="btn" onClick={onRetry}>
        Try again
      </button>
    </div>
  );
}

/** A player's name as a link-styled button that opens his profile. */
function Name({ uid, name, onOpen }: { uid: number; name: string; onOpen: (uid: number) => void }) {
  return (
    <button type="button" className="link-button" onClick={() => onOpen(uid)}>
      {name}
    </button>
  );
}

/** The Expiring table's ability cell: CA, the 3-year forecast or PA, as Judge by says, coloured by its band. */
function JudgedCell({ p, mode }: { p: OverviewPlayer; mode: SquadViewChoice }) {
  const { value } = judgedAbility(p, mode);
  return <td className={value == null ? "num" : `num rated ${abilityBand(value)}`}>{value ?? ""}</td>;
}

function BestXiCard({
  view,
  load,
  onRetry,
  injured,
  onInjured,
  shape,
  onShape,
  injuredOut,
  onOpen,
  onAnalysis,
}: {
  view: SquadView;
  load: BestXiLoad;
  onRetry: () => void;
  injured: BestXiInjured;
  onInjured: (v: BestXiInjured) => void;
  shape: BestXiShape;
  onShape: (v: BestXiShape) => void;
  injuredOut: number | null;
  onOpen: (uid: number) => void;
  onAnalysis: () => void;
}) {
  const pick = load.state === "ready" ? pickShape(load.xi, shape, pickedUids(view).size > 0) : null;
  const yours = pick?.shape === "yours";
  const bestVal = pick?.formation ?? null;
  const xiRefresh = useRefreshPulse(
    [bestVal, load.state === "ready" ? load.mode : null, injured, pick?.shape],
    load.state === "ready" && !load.updating && bestVal !== null,
  );
  const analysisLink = (
    <button type="button" className="link-button ov-go" onClick={onAnalysis}>
      Analysis →
    </button>
  );
  const controls = (
    <div className="ov-head-controls">
      {load.state === "ready" && load.updating && (
        <span className="ov-updating" role="status">
          Updating…
        </span>
      )}
      {pick?.switchable && <ShapeSwitch value={pick.shape} onChange={onShape} />}
      <InjurySwitch
        value={injured}
        onChange={onInjured}
        disabledTitle={yours ? "Your XI is shown as picked in FM; injured players are marked" : undefined}
      />
    </div>
  );
  const heading = shapeHeading(pick?.shape ?? "best");
  if (load.state !== "ready" || pick === null || pick.formation === null) {
    return (
      <section className="card ov-card ov-xi" aria-label={heading}>
        <div className="ov-head">
          <h3>{heading}</h3>
          <div className="ov-head-controls">
            {controls}
            {analysisLink}
          </div>
        </div>
        {load.state === "loading" ? (
          <OverviewPitchSkeleton />
        ) : load.state === "error" ? (
          <CardProblem message={load.message} onRetry={onRetry} />
        ) : (
          <p className="muted">No formation could be filled from your squad.</p>
        )}
      </section>
    );
  }
  const best = pick.formation;
  // Your XI is FM's own pick: nothing to compare it with, and Fit only does not apply (its injured are marked)
  const pickedAvg = yours ? null : pickedAverage(view);
  const diffRows = yours ? null : bestXiDiffRows(best, view);
  const hurt = injuredInXiText(best);
  const swaps = !yours && injured === "fit" && pick.other ? replacements(pick.other, best) : null;
  const fitOnly = injured === "fit" && !yours;
  const footer = (
    <div className="ov-xi-foot" data-refresh={xiRefresh}>
      <p className="ov-xi-avg">
        <span className="ov-label">XI average</span>{" "}
        <strong className={`ov-big rated ${ratingBand(best.xi_avg)}`}>{formatScore(best.xi_avg)}</strong>
        {pickedAvg !== null && <span className="muted"> vs your XI {formatScore(pickedAvg)}</span>}
      </p>
      {diffRows &&
        (diffRows.length === 0 ? (
          <p className="muted">The same players as your XI.</p>
        ) : (
          <div className="ov-xi-diff-wrap">
            <table className="ov-table ov-xi-diff" aria-label="Changes from your XI">
              <thead>
                <tr>
                  <th className="ov-in">In</th>
                  <th className="ov-out">Out</th>
                </tr>
              </thead>
              <tbody>
                {diffRows.map((row, i) => (
                  <tr key={row.incoming?.uid ?? row.outgoing?.uid ?? i}>
                    <td>
                      {row.incoming && (
                        <span className="ov-xi-diff-cell">
                          <ListPhoto uid={row.incoming.uid} name={row.incoming.name} />
                          <button type="button" className="link-button" onClick={() => onOpen(row.incoming!.uid)}>
                            {row.incoming.name}
                          </button>
                          <span className="muted">{row.incoming.position}</span>
                        </span>
                      )}
                    </td>
                    <td>
                      {row.outgoing && (
                        <span className="ov-xi-diff-cell">
                          <ListPhoto uid={row.outgoing.uid} name={row.outgoing.name} />
                          <button type="button" className="link-button" onClick={() => onOpen(row.outgoing!.uid)}>
                            {row.outgoing.name}
                          </button>
                          <span className="muted">{row.outgoing.position}</span>
                        </span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ))}
      {!fitOnly && hurt && <p className="ov-hurt">{hurt}</p>}
      {fitOnly &&
        (swaps === "formation" ? (
          <p className="muted">Formation changes without injured players</p>
        ) : swaps !== null ? (
          swaps.out.length + swaps.in.length > 0 &&
          (swaps.pairs ? (
            <p>
              {swaps.pairs.map((p, i) => (
                <span key={`${p.out}-${p.in}`}>
                  {i > 0 && " · "}
                  {p.out} <span className="ov-out">(injured)</span> → {p.in}
                </span>
              ))}
            </p>
          ) : (
            <p>
              <span className="ov-out">Out injured:</span> {swaps.out.join(", ") || "none"} ·{" "}
              <span className="ov-in">In:</span> {swaps.in.join(", ") || "none"}
            </p>
          ))
        ) : (
          injuredOut !== null && injuredOut > 0 && <p className="muted">{injuredOut} injured left out</p>
        ))}
    </div>
  );
  return (
    <div className="ov-xi" data-updating={load.updating ? "true" : undefined}>
      <FormationPreviewCard
        formation={best}
        heading={heading}
        mode={load.mode}
        onOpen={onOpen}
        titleRight={analysisLink}
        controls={controls}
        caption={shapeCaption(pick) ?? undefined}
        footer={footer}
        refresh={xiRefresh}
      />
    </div>
  );
}

function FinancesCard({
  mode,
  ready,
  body,
  balance,
  picked,
  onOpen,
}: {
  mode: SquadViewChoice;
  /** The overview has loaded: its headings go in the card's grid, the Expiring one beside the title. */
  ready: boolean;
  body: (render: (o: SquadOverviewData) => React.ReactNode) => React.ReactNode;
  balance: number | null;
  picked: Set<number>;
  onOpen: (uid: number) => void;
}) {
  const { t } = useTranslation("screens");
  const { money } = useApp();
  const { openPlayers } = useNav();
  const finRefresh = useRefreshPulse([mode, money.currency, money.period], ready);
  const suffix = WAGE_PERIODS[money.period].suffix;
  const head = (
    <div className="ov-head ov-fin-head">
      <h3>{t("squadViews.overviewFinances")}</h3>
      <span className="ov-sub">first team · wages per {money.period}</span>
    </div>
  );
  return (
    <section className="card ov-card ov-fin" aria-label="Finances and contracts" data-card-refresh={finRefresh}>
      {!ready && head}
      {body((o) => {
        const widths = bucketWidths(o.contract_buckets.map((b) => b.count));
        const paid = payroll(o);
        const transfer = transferBudget(o);
        const room = wageRoom(paid.amount, o.wage_budget);
        return (
          <div className="ov-fin-body">
            {head}
            <div className="ov-head ov-fin-exp-head">
              <span className="ov-sect">
                Expiring within 12 months · {o.expiring.length} {o.expiring.length === 1 ? "player" : "players"}
              </span>
              {openPlayers && (
                <button
                  type="button"
                  className="link-button ov-go"
                  onClick={() => {
                    const ask = contractsSeeAll(o.club_uid);
                    openPlayers(ask.filters, ask.columns);
                  }}
                >
                  See all in Players →
                </button>
              )}
            </div>
            <div className="ov-fin-left">
              <div className="ov-tiles">
                <div
                  className="ov-tile"
                  title="What is left of the transfer budget (the game's Available Budget), and what has been spent on transfers this season"
                >
                  <span className="ov-label">{t("squadViews.transferBudget")}</span>
                  <strong className="ov-big">
                    {transfer.left != null ? formatMoney(transfer.left, money) : "—"}
                    {transfer.left != null && transfer.spent != null && <small> left</small>}
                  </strong>
                  {transfer.spent != null && (
                    <span className="ov-tile-sub">{formatMoney(transfer.spent, money)} spent this season</span>
                  )}
                </div>
                <div
                  className="ov-tile"
                  title="The club's bank balance, as on the game's Finances screen: all of its money, not what is left of the transfer budget"
                >
                  <span className="ov-label">Balance</span>
                  <strong className="ov-big">{balance != null ? formatMoney(balance, money) : "—"}</strong>
                </div>
                <div
                  className="ov-tile"
                  title={
                    paid.fromGame
                      ? "What the club pays its players each week, in every team, bonuses included: the game's Spending Salary, the figure the wage budget is measured against. Staff wages are not in it. The line below is the first team's share."
                      : "Every contract with the club, players and staff in every team (the game's payroll was not read, so bonuses are not included). The line below is the first team's share."
                  }
                >
                  <span className="ov-label">Wages</span>
                  <strong className="ov-big">
                    {formatWage(paid.amount, money)} <small>{suffix}</small>
                  </strong>
                  {o.league && (
                    <span className="ov-tile-sub">{formatWage(o.league.weekly_wage, money)} of it first team</span>
                  )}
                </div>
                <div className="ov-tile">
                  <span className="ov-label">{t("squadViews.wageBudget")}</span>
                  {o.wage_budget != null ? (
                    <strong className="ov-big">
                      {formatWage(o.wage_budget, money)} <small>{suffix}</small>
                    </strong>
                  ) : (
                    <strong className="ov-big">—</strong>
                  )}
                </div>
              </div>
              {room ? (
                <>
                  <div
                    className="ov-bar-label"
                    title="Wages against the wage budget, as on the game's Payroll Budget screen"
                  >
                    <span>{Math.round(room.pct * 10) / 10}% of the wage budget used</span>
                    <span className={room.tone === "bad" ? "ov-out" : "muted"}>
                      {formatWage(Math.abs(room.room), money)}
                      {suffix} {room.room < 0 ? "over" : "room"}
                    </span>
                  </div>
                  <div className="sa-bar-track ov-budget-bar" aria-hidden="true">
                    <div className="sa-bar-fill" data-tone={room.tone} style={{ width: `${room.pct}%` }} />
                  </div>
                </>
              ) : (
                <div className="ov-bar-label">
                  <span>Wages against budget</span>
                  <span className="muted">no wage budget read</span>
                </div>
              )}
              <div className="ov-sect">Contracts by years left</div>
              {o.contract_buckets.map((b, i) => (
                <div key={b.label} className="sa-bar-row">
                  <span className="muted">{b.label}</span>
                  <div className="sa-bar-track">
                    <div className="sa-bar-fill" data-tone={b.tone} style={{ width: `${widths[i]}%` }} />
                  </div>
                  <span className="num">{b.count}</span>
                </div>
              ))}
            </div>
            <div className="ov-fin-right">
              {o.expiring.length === 0 ? (
                <p className="muted">{overviewEmptyText("expiring")}</p>
              ) : (
                <div className="ov-scroll">
                  <table className="ov-table">
                    <thead>
                      <tr>
                        <th>Player</th>
                        <th>Pos</th>
                        <th className="num">Age</th>
                        <th className="num" title={judgedAbilityTitle(mode)}>
                          {judgedAbility({ ca: 0, pa: 0, forecast_ca: null }, mode).label}
                        </th>
                        <th className="num">Wage</th>
                        <th className="num">Expires</th>
                      </tr>
                    </thead>
                    <tbody data-refresh={finRefresh}>
                      {o.expiring.map((p) => (
                        <tr key={p.uid}>
                          <td className="ov-who">
                            <CompareButton uid={p.uid} name={p.name} kind="player" />
                            <Star uid={p.uid} name={p.name} />
                            <ListPhoto uid={p.uid} name={p.name} />
                            <Name uid={p.uid} name={p.name} onOpen={onOpen} />
                            {picked.has(p.uid) && <span className="squad-tag starts">My XI</span>}
                            <InjuryTag facts={p} />
                          </td>
                          <td>{p.position}</td>
                          <td className="num">{p.age ?? ""}</td>
                          <JudgedCell p={p} mode={mode} />
                          <td className="num">{p.weekly_wage == null ? "" : formatWage(p.weekly_wage, money)}</td>
                          <td className="num">{p.expires_on ? formatMonthYear(p.expires_on) : ""}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
              {o.top_wages.length > 0 && (
                <>
                  <div className="ov-sect">Highest wages</div>
                  <div className="ov-wages-row">
                    <p className="ov-wages">
                      {o.top_wages.map((p, i) => (
                        <span key={p.uid} className="ov-wage-item">
                          {i > 0 && (
                            <span className="ov-dot" aria-hidden="true">
                              ·
                            </span>
                          )}
                          <ListPhoto uid={p.uid} name={p.name} />
                          <Name uid={p.uid} name={p.short_name} onOpen={onOpen} />
                          <span className="muted">{p.weekly_wage == null ? "" : formatWage(p.weekly_wage, money)}</span>
                        </span>
                      ))}
                    </p>
                  </div>
                </>
              )}
            </div>
          </div>
        );
      })}
    </section>
  );
}

/** The tiles and the first team's availability by area on the left, the injured and returning players on the right. */
function InjuriesBody({
  rows,
  areas,
  picked,
  best,
  onOpen,
}: {
  rows: OverviewPlayer[];
  areas: AreaAvailability[];
  picked: Set<number>;
  best: Set<number>;
  onOpen: (uid: number) => void;
}) {
  const { injured, returning } = splitInjuries(rows);
  const s = injurySummary(rows, picked);
  const who = (p: OverviewPlayer) => {
    const team = teamTag(p.team_type);
    return (
      <td className="ov-who">
        <CompareButton uid={p.uid} name={p.name} kind="player" />
        <Star uid={p.uid} name={p.name} />
        <ListPhoto uid={p.uid} name={p.name} />
        <Name uid={p.uid} name={p.name} onOpen={onOpen} /> <span className="ov-pos">{p.position}</span>
        {team && <span className="squad-tag">{team}</span>}
        {picked.has(p.uid) && <span className="squad-tag starts">My XI</span>}
        {best.has(p.uid) && <span className="squad-tag ov-best-tag">Best XI</span>}
      </td>
    );
  };
  const table =
    rows.length === 0 ? (
      <p className="muted">{overviewEmptyText("injuries")}</p>
    ) : (
      <div className="ov-scroll">
        {/* one table, so the out and the returning players' columns line up */}
        <table className="ov-table ov-inj-table">
          <thead>
            <tr>
              <th>Player</th>
              <th>Injury</th>
              <th className="num">{injured.length > 0 ? "Out for" : "Fit"}</th>
            </tr>
          </thead>
          <tbody>
            {injured.map((p) => (
              <tr key={p.uid}>
                {who(p)}
                <td className="muted ov-injury-name">{p.injury_name ?? ""}</td>
                <td className="num ov-out">{outFor(p.injury_days) ?? "—"}</td>
              </tr>
            ))}
            {returning.length > 0 && (
              <tr className="ov-sect-row">
                <td colSpan={3}>
                  <div className="ov-sect">Back in training, not fully fit</div>
                </td>
              </tr>
            )}
            {returning.map((p) => {
              const fit = dayMonth(p.injury_fit);
              return (
                <tr key={p.uid}>
                  {who(p)}
                  <td className="muted ov-injury-name">{p.injury_name ?? ""}</td>
                  <td className="num ov-warn">{fit ? `fit ${fit}` : ""}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    );
  return (
    <div className="ov-inj-body">
      <div className="ov-inj-left">
        <div className="ov-tiles">
          <div className="ov-tile" title="Injured players in every team, not yet back in training">
            <span className="ov-label">Out</span>
            <strong className={`ov-big${s.out > 0 ? " ov-out" : ""}`}>{s.out}</strong>
            {picked.size > 0 && <span className="ov-tile-sub">{s.inXi} in your XI</span>}
          </div>
          <div className="ov-tile" title="Back in training but not fully fit; they can play">
            <span className="ov-label">Returning</span>
            <strong className={`ov-big${s.returning > 0 ? " ov-warn" : ""}`}>{s.returning}</strong>
            {s.nextFit && <span className="ov-tile-sub">next fully fit {s.nextFit}</span>}
          </div>
          <div className="ov-tile" title="The injured player out for longest">
            <span className="ov-label">Longest out</span>
            <strong className="ov-big">{s.longest ? s.longest.text : "—"}</strong>
            {s.longest && <span className="ov-tile-sub">{s.longest.name}</span>}
          </div>
          <div className="ov-tile" title="Injured players the table shows back within 2 weeks or less">
            <span className="ov-label">Back within 2 weeks</span>
            <strong className="ov-big">{s.backSoon}</strong>
            {s.out > 0 && <span className="ov-tile-sub">of {s.out} out</span>}
          </div>
        </div>
        <div className="ov-sect">First team available</div>
        {areaRows(areas).map((a) => (
          <div key={a.area} className="sa-bar-row ov-area-row" title={a.title}>
            <span className="muted">{a.area}</span>
            <div className="sa-bar-track">
              <div className="sa-bar-fill" data-tone={a.tone} style={{ width: `${a.pct}%` }} />
            </div>
            <span className="num">
              {a.available}/{a.players}
            </span>
          </div>
        ))}
      </div>
      <div className="ov-inj-right">{table}</div>
    </div>
  );
}

function YouthCard({
  mode,
  data,
  body,
  onOpen,
}: {
  mode: SquadViewChoice;
  data: SquadOverviewData | null;
  body: (render: (o: SquadOverviewData) => React.ReactNode) => React.ReactNode;
  onOpen: (uid: number) => void;
}) {
  const { t } = useTranslation("screens");
  const { openPlayers } = useNav();
  const ythRefresh = useRefreshPulse([mode], data !== null);
  // the column Judge by points at is in bold
  const judged = (m: SquadViewChoice) => (m === mode ? "true" : undefined);
  return (
    <section className="card ov-card ov-yth" aria-label={t("squadViews.overviewYoungsters")} data-card-refresh={ythRefresh}>
      <div className="ov-head">
        <h3>{t("squadViews.overviewYoungsters")}</h3>
        <span className="ov-sub">21 and under</span>
        {data && openPlayers && (
          <button
            type="button"
            className="link-button ov-go"
            onClick={() => {
              const ask = youthSeeAll(data.club_uid);
              openPlayers(ask.filters, ask.columns, ask.sort);
            }}
          >
            See all →
          </button>
        )}
      </div>
      {body((o) =>
        o.youth.length === 0 ? (
          <p className="muted">{overviewEmptyText("youth")}</p>
        ) : (
          <div className="ov-scroll">
            <table className="ov-table">
              <thead>
                <tr>
                  <th>Player</th>
                  <th>Team</th>
                  <th className="num">Age</th>
                  <th>Pos</th>
                  <th className="num" data-judged={judged("now")}>
                    CA
                  </th>
                  <th className="num" data-judged={judged("forecast")}>
                    3Y
                  </th>
                  <th className="num" data-judged={judged("pa")}>
                    PA
                  </th>
                </tr>
              </thead>
              <tbody data-refresh={ythRefresh}>
                {o.youth.map((p) => (
                  <tr key={p.uid}>
                    <td className="ov-who">
                      <CompareButton uid={p.uid} name={p.name} kind="player" />
                      <Star uid={p.uid} name={p.name} />
                      <ListPhoto uid={p.uid} name={p.name} />
                      <Name uid={p.uid} name={p.name} onOpen={onOpen} />
                      <InjuryTag facts={p} />
                      {p.on_loan_at && (
                        <span className="squad-tag away" title={`Out on loan at ${p.on_loan_at}`}>
                          At {p.on_loan_at}
                        </span>
                      )}
                    </td>
                    <td className="ov-pos">{youthTeamText(p)}</td>
                    <td className="num">{p.age ?? ""}</td>
                    <td>{p.position}</td>
                    <td className={`num rated ${abilityBand(p.ca)}`} data-judged={judged("now")}>
                      {p.ca}
                    </td>
                    <td className="num" data-judged={judged("forecast")}>
                      {p.forecast_ca ?? ""}
                    </td>
                    <td className={`num rated ${abilityBand(p.pa)}`} data-judged={judged("pa")}>
                      {p.pa}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ),
      )}
    </section>
  );
}

/**
 * Top Performers: this season's competitive appearances for the club (last season's until this one has a match), ranked
 * by average rating among players with enough rated appearances; the rest follow, dimmed. "See all" opens the Players
 * list with the season's columns.
 */
function PerformersCard({
  data,
  body,
  onOpen,
}: {
  data: SquadOverviewData | null;
  body: (render: (o: SquadOverviewData) => React.ReactNode) => React.ReactNode;
  onOpen: (uid: number) => void;
}) {
  const { t } = useTranslation("screens");
  const { openPlayers } = useNav();
  const top = data?.top_performers ?? null;
  return (
    <section className="card ov-card ov-top" aria-label={t("squadViews.overviewTopPerformers")}>
      <div className="ov-head">
        <h3>{t("squadViews.overviewTopPerformers")}</h3>
        {top && <span className="ov-sub">{performersSeason(top)}</span>}
        {data && top && openPlayers && (
          <button
            type="button"
            className="link-button ov-go"
            onClick={() => {
              const ask = performersSeeAll(data.club_uid, top.current);
              openPlayers(ask.filters, ask.columns, ask.sort);
            }}
          >
            See all →
          </button>
        )}
      </div>
      {body((o) => {
        const t = o.top_performers;
        if (!t || t.players.length === 0) return <p className="muted">{overviewEmptyText("performers")}</p>;
        return (
          <>
            <div className="ov-scroll">
              <table className="ov-table">
                <thead>
                  <tr>
                    <th>Player</th>
                    <th>Pos</th>
                    <th className="num" title="Starts (appearances as a substitute)">
                      Apps
                    </th>
                    <th className="num" title="Goals">
                      Gls
                    </th>
                    <th className="num" title="Assists">
                      Ast
                    </th>
                    <th className="num" title="Player of the match">
                      PoM
                    </th>
                    <th className="num" title="Average match rating">
                      Av Rat
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {t.players.map((p) => {
                    const ranked = isRanked(p, t.min_apps);
                    return (
                      <tr
                        key={p.uid}
                        data-dim={ranked ? undefined : "true"}
                        title={ranked ? undefined : `Fewer than ${t.min_apps} rated appearances: not ranked`}
                      >
                        <td className="ov-who">
                          <CompareButton uid={p.uid} name={p.name} kind="player" />
                          <Star uid={p.uid} name={p.name} />
                          <ListPhoto uid={p.uid} name={p.name} />
                          <Name uid={p.uid} name={p.name} onOpen={onOpen} />
                          {p.on_loan_at && (
                            <span className="squad-tag away" title={`Out on loan at ${p.on_loan_at}`}>
                              At {p.on_loan_at}
                            </span>
                          )}
                        </td>
                        <td>{p.position}</td>
                        <td className="num">{appsText(p.starts, p.subs)}</td>
                        <td className="num">{p.goals}</td>
                        <td className="num">{p.assists}</td>
                        <td className="num">{p.player_of_match}</td>
                        <td className={p.rating == null || !ranked ? "num" : `num rated ${matchRatingBand(p.rating)}`}>
                          {matchRating(p.rating)}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            <p className="ov-note">League and cup matches. Ranked with at least {t.min_apps} rated appearances.</p>
          </>
        );
      })}
    </section>
  );
}
