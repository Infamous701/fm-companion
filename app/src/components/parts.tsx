import type { ReactNode } from "react";
import type { ProjectedValue } from "../bindings";
import { gainText, projectedTitle } from "../lib/atPa";
import type { Mark } from "../lib/roles";
import { attributeLabel, type Group } from "../lib/groups";
import { useApp } from "../lib/context";
import { InfoIcon } from "./Icons";
import { WAGE_PERIODS, formatMoney, formatPounds, formatWage } from "../lib/money";
import { isTopRating, ratingBand } from "../lib/ratings";

/** A small ⓘ with the longer explanation on hover (and for screen readers), so the screen itself stays short. */
export function InfoTip({ text }: { text: string }) {
  return (
    <span className="info-tip" tabIndex={0} role="img" aria-label={text} title={text}>
      <InfoIcon />
    </span>
  );
}

/** Marks a value that has not been checked against the game. */
export function UnverifiedBadge({ title }: { title?: string }) {
  return (
    <span className="badge warn" title={title ?? "Not yet checked against the game"}>
      unverified
    </span>
  );
}

/** Stored pounds shown in the chosen currency, with the stored amount on hover and beside it. */
/** An amount in the chosen currency, with the game's own pounds after it (`original={false}` leaves that out; it stays in the tooltip). */
export function Money({ pounds, suffix, wage, original = true }: { pounds: number; suffix?: string; wage?: boolean; original?: boolean }) {
  const { money } = useApp();
  const converted = wage ? formatWage(pounds, money) : formatMoney(pounds, money);
  const unit = wage ? WAGE_PERIODS[money.period].suffix : suffix;
  return (
    <span title={`Stored by the game as ${formatPounds(pounds)}${wage ? " a week" : ""}`}>
      {converted}
      {unit ? ` ${unit}` : ""}
      {original && (money.currency !== "GBP" || (wage && money.period !== "week")) && (
        <span className="muted">
          {" "}
          ({formatPounds(pounds)}
          {wage ? "/wk" : ""})
        </span>
      )}
    </span>
  );
}

export interface Row {
  key: string;
  value: number;
  unverified: boolean;
}

/**
 * One group of attributes, rows in the order the group lists them. Keys the person lacks are skipped. With
 * `projected` (the "at PA" view), a row the projection covers shows its projected value and the change; the
 * others keep today's value. With `marks` (a role picked in the Roles card), the attributes it counts or
 * counts against are highlighted.
 */
export function AttributeGroup({ group, values, isUnverified, projected, marks }: {
  group: Group;
  values: Map<string, number>;
  isUnverified: (key: string) => boolean;
  projected?: Map<string, ProjectedValue>;
  marks?: Map<string, Mark>;
}) {
  const rows: Row[] = group.keys
    .filter((k) => values.has(k))
    .map((k) => ({ key: k, value: values.get(k) as number, unverified: isUnverified(k) }));
  if (rows.length === 0) return null;
  return (
    <div className={`attr-group${group.hiddenInGame ? " hidden-group" : ""}`}>
      <h3>{group.title}</h3>
      <ul>
        {rows.map((r) => {
          const p = projected?.get(r.key);
          const shown = p ? p.value : r.value;
          const gain = p ? gainText(r.value, p.value) : "";
          return (
            <li key={r.key} className={marks?.has(r.key) ? `mark-${marks.get(r.key)}` : undefined}>
              <span className="attr-name">{attributeLabel(r.key)}</span>
              {projected && (
                <span className={`attr-gain${gain.startsWith("+") ? " up" : gain ? " down" : ""}`} aria-hidden={!gain}>
                  {gain}
                </span>
              )}
              <span
                className={`attr-val ${ratingBand(shown)}${isTopRating(shown) ? " top" : ""}${p?.uncertain ? " uncertain" : ""}`}
                title={p ? projectedTitle(r.value, p) : undefined}
              >
                {shown}
              </span>
              {r.unverified && !group.hiddenInGame && <UnverifiedBadge />}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

export function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <dt>{label}</dt>
      <dd>{children}</dd>
    </>
  );
}
