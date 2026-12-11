/** What a player's stored value is: the game's, or, for a player who is not for sale (the game gives none), the app's
 * estimate (docs/value.md). */
export type ValueKind = "game" | "estimate" | "none";

type Valued = {
  value: number | null;
  value_estimate: boolean;
};

export function valueKind(p: Valued): ValueKind {
  if (p.value == null) return "none";
  return p.value_estimate ? "estimate" : "game";
}

/** An estimate is shown as a range, from the estimate divided by a factor to the estimate times it. The factor holds
 * about two in three first-team players at clubs the model never saw, in two saves; the estimate is a little closer
 * from CA 100 up: x1.56 below, x1.4-1.5 above (`research/value/fit.js`, "range width by ability"; docs/value.md). */
export function rangeFactor(ca: number): number {
  return ca >= 100 ? 1.5 : 1.6;
}

/** The range an estimate is shown as, low and high, in pounds, for a player of current ability `ca`. */
export function valueRange(pounds: number, ca: number): [number, number] {
  const f = rangeFactor(ca);
  return [pounds / f, pounds * f];
}

/** The one figure shown for a value, the same on every screen: the game's value as it is, the app's estimate after a
 * "~" ("~€210M"). The estimate's range is in its tooltip (`valueTooltip`). */
export function valueFigure(kind: ValueKind, pounds: number, money: (pounds: number) => string): string {
  return kind === "estimate" ? `~${money(pounds)}` : money(pounds);
}

/** The value as plain words, for places without a tooltip (Compare): "NFS ~€210M", "€1.2M". */
export function valueLabel(kind: ValueKind, pounds: number | null, money: (pounds: number) => string, notForSale = false): string | null {
  if (pounds == null) return notForSale ? "Not for sale" : null;
  return kind === "game" ? money(pounds) : `NFS ${valueFigure(kind, pounds, money)}`;
}

/** The short note after the figure in a profile: "estimate". */
export function valueNote(kind: ValueKind): string | null {
  return kind === "estimate" ? "estimate" : null;
}

/** The tooltip on a not-for-sale player's figure: why there is no game value, and the app's estimate's range, which
 * `ca` sets (docs/value.md). None for the game's own value. */
export function valueTooltip(kind: ValueKind, pounds: number | null, ca: number | null, money: (pounds: number) => string): string | undefined {
  const lead = "Not for sale: FM shows no value for him.";
  if (kind === "estimate" && pounds != null) {
    const [lo, hi] = valueRange(pounds, ca ?? 100).map(money);
    return `${lead} This is the app's estimate: likely ${lo} – ${hi}.`;
  }
  if (kind === "none") return lead;
  return undefined;
}
