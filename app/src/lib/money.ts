// Money. The database stores whole pounds exactly as the game does; what the user sees is a chosen
// currency at a rate they can edit (the game's own exchange rate is not read).

export type Currency = "GBP" | "EUR" | "USD";

export const CURRENCIES: Record<Currency, { symbol: string; name: string; defaultRate: number }> = {
  GBP: { symbol: "£", name: "Pound", defaultRate: 1 },
  EUR: { symbol: "€", name: "Euro", defaultRate: 1.1641 }, // FM27's own rate (2026-12-05: £5,636,397 shows as €6,561,336)
  USD: { symbol: "$", name: "US dollar", defaultRate: 1.32 },
};

export const CURRENCY_CODES = Object.keys(CURRENCIES) as Currency[];

/** The game stores wages per week; like the game, the app can show them per week, month or year. */
export type WagePeriod = "week" | "month" | "year";

export const WAGE_PERIODS: Record<WagePeriod, { name: string; suffix: string; perWeek: number }> = {
  week: { name: "Per week", suffix: "/wk", perWeek: 1 },
  month: { name: "Per month", suffix: "/mo", perWeek: 52 / 12 },
  year: { name: "Per year", suffix: "/yr", perWeek: 52 },
};

export const WAGE_PERIOD_CODES = Object.keys(WAGE_PERIODS) as WagePeriod[];

export function isWagePeriod(s: string | null | undefined): s is WagePeriod {
  return s === "week" || s === "month" || s === "year";
}

export interface MoneySetting {
  currency: Currency;
  /** Units of each currency per pound. GBP is always 1. */
  rates: Record<Currency, number>;
  /** How wages are shown and typed. Values are always stored per week. */
  period: WagePeriod;
}

export const DEFAULT_MONEY: MoneySetting = {
  currency: "EUR",
  rates: { GBP: 1, EUR: CURRENCIES.EUR.defaultRate, USD: CURRENCIES.USD.defaultRate },
  period: "week",
};

/** A rate typed by the user: a positive, finite number; anything else is rejected. */
export function parseRate(text: string): number | null {
  const n = Number(text.trim().replace(",", "."));
  return Number.isFinite(n) && n > 0 && n < 1000 ? n : null;
}

export function isCurrency(s: string | null | undefined): s is Currency {
  return s === "GBP" || s === "EUR" || s === "USD";
}

/** Reads the settings the app stores (`currency`, `rate.EUR`, `rate.USD`), falling back to defaults. */
export function moneyFromSettings(get: (key: string) => string | null | undefined): MoneySetting {
  const currency = get("currency");
  const rate = (c: Currency) => parseRate(get(`rate.${c}`) ?? "") ?? CURRENCIES[c].defaultRate;
  return {
    currency: isCurrency(currency) ? currency : DEFAULT_MONEY.currency,
    rates: { GBP: 1, EUR: rate("EUR"), USD: rate("USD") },
    period: isWagePeriod(get("wage_period")) ? (get("wage_period") as WagePeriod) : DEFAULT_MONEY.period,
  };
}

export function convert(pounds: number, m: MoneySetting): number {
  return pounds * m.rates[m.currency];
}

/** Money fields stored per week, shown and typed in the chosen period: a person's wage, a club's wage budget and payroll. */
const WAGE_FIELDS: ReadonlySet<string> = new Set(["wage", "wage_budget", "wage_payroll"]);
export const isWageField = (key: string): boolean => WAGE_FIELDS.has(key);

/** Units of the chosen currency per stored pound for a field: wages also follow the chosen period. */
export function unitsPerPound(key: string, m: MoneySetting): number {
  return convert(1, m) * (isWageField(key) ? WAGE_PERIODS[m.period].perWeek : 1);
}

function trim(n: number): string {
  return n.toFixed(1).replace(/\.0$/, "");
}

/** The way FM abbreviates: 950, 1.7K, 12K, 350K, 1.6M, 169M. */
export function abbreviate(n: number): string {
  const a = Math.abs(n);
  if (a < 999.5) return String(Math.round(n));
  if (a < 10_000) return `${trim(n / 1_000)}K`;
  if (a < 999_500) return `${Math.round(n / 1_000)}K`;
  if (a < 10_000_000) return `${trim(n / 1_000_000)}M`;
  if (a < 999_500_000) return `${Math.round(n / 1_000_000)}M`;
  return `${trim(n / 1_000_000_000)}B`;
}

/** Stored pounds in the chosen currency, abbreviated: "€1.7K", "-€5M". */
export function formatMoney(pounds: number, m: MoneySetting): string {
  const v = convert(pounds, m);
  const sign = v < 0 ? "-" : "";
  return `${sign}${CURRENCIES[m.currency].symbol}${abbreviate(Math.abs(v))}`;
}

/** A stored weekly wage in the chosen currency and period, abbreviated: "€7.4K". */
export function formatWage(weeklyPounds: number, m: MoneySetting): string {
  const v = weeklyPounds * unitsPerPound("wage", m);
  const sign = v < 0 ? "-" : "";
  return `${sign}${CURRENCIES[m.currency].symbol}${abbreviate(Math.abs(v))}`;
}

/** The stored amount exactly, in pounds: "£1,500", "-£1,500". */
export function formatPounds(pounds: number): string {
  const rounded = Math.round(pounds);
  const sign = rounded < 0 ? "-" : "";
  return `${sign}£${Math.abs(rounded).toLocaleString("en-GB")}`;
}
