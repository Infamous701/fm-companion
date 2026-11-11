import type { ReactNode } from "react";
import { attributeLabel, type Group } from "../lib/groups";
import { useApp } from "../lib/context";
import { WAGE_PERIODS, formatMoney, formatPounds, formatWage } from "../lib/money";

/** Marks a value that has not been checked against the game. */
export function UnverifiedBadge({ title }: { title?: string }) {
  return (
    <span className="badge warn" title={title ?? "Not yet checked against the game"}>
      unverified
    </span>
  );
}

/** Stored pounds shown in the chosen currency, with the stored amount on hover and beside it. */
export function Money({ pounds, suffix, wage }: { pounds: number; suffix?: string; wage?: boolean }) {
  const { money } = useApp();
  const converted = wage ? formatWage(pounds, money) : formatMoney(pounds, money);
  const unit = wage ? WAGE_PERIODS[money.period].suffix : suffix;
  return (
    <span title={`Stored by the game as ${formatPounds(pounds)}${wage ? " a week" : ""}`}>
      {converted}
      {unit ? ` ${unit}` : ""}
      {(money.currency !== "GBP" || (wage && money.period !== "week")) && (
        <span className="muted">
          {" "}
          ({formatPounds(pounds)}
          {wage ? "/wk" : ""})
        </span>
      )}
    </span>
  );
}

/** FM colours attributes by how good they are. */
export function valueClass(v: number): string {
  if (v >= 18) return "v5";
  if (v >= 15) return "v4";
  if (v >= 11) return "v3";
  if (v >= 6) return "v2";
  return "v1";
}

export interface Row {
  key: string;
  value: number;
  unverified: boolean;
}

/** One group of attributes, rows in the order the group lists them. Keys the person lacks are skipped. */
export function AttributeGroup({ group, values, isUnverified }: {
  group: Group;
  values: Map<string, number>;
  isUnverified: (key: string) => boolean;
}) {
  const rows: Row[] = group.keys
    .filter((k) => values.has(k))
    .map((k) => ({ key: k, value: values.get(k) as number, unverified: isUnverified(k) }));
  if (rows.length === 0) return null;
  return (
    <div className={`attr-group${group.hiddenInGame ? " hidden-group" : ""}`}>
      <h3>{group.title}</h3>
      {group.hiddenInGame && <p className="muted small">FM does not show these, so they cannot be compared on screen.</p>}
      <ul>
        {rows.map((r) => (
          <li key={r.key}>
            <span className="attr-name">{attributeLabel(r.key)}</span>
            <span className={`attr-val ${valueClass(r.value)}`}>{r.value}</span>
            {r.unverified && !group.hiddenInGame && <UnverifiedBadge />}
          </li>
        ))}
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
