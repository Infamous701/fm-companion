// Money. The database stores whole pounds exactly as the game does; what the user sees is a chosen
// currency at the game's own exchange rate (fixed here: the scan does not read it).

import { t } from "../i18n";

export type Currency = "GBP" | "EUR" | "USD" | "AUD" | "BRL" | "JPY" | "MXN" | "SAR" | "CHF" | "TRY";

/** Ten of the 51 currencies FM's Preferences offer (all listed in `docs/currencies.md`), in the app's order: the three
 * most used first, then the rest A–Z by name. `plural` reads in sentences ("in euros"); a symbol that ends in a letter
 * gets a space before the figure ("CHF 1.7M"). */
export const CURRENCIES: Record<Currency, { symbol: string; name: string; plural: string; defaultRate: number }> = {
  // FM27's own rates, units per pound, read from memory on 2026-12-11 (nation + 0x100 -> currency + 0x38, a float per
  // pound): the same in a new save (2026) and one ten seasons in (2036), so fixed for the game. The euro matches FM's
  // screens (£5,636,397 shows as €6,561,336).
  EUR: { symbol: "€", name: "Euro", plural: "euros", defaultRate: 1.1641 },
  GBP: { symbol: "£", name: "Pound sterling", plural: "pounds", defaultRate: 1 },
  USD: { symbol: "$", name: "US dollar", plural: "US dollars", defaultRate: 1.3476 },
  AUD: { symbol: "A$", name: "Australian dollar", plural: "Australian dollars", defaultRate: 1.8865 },
  BRL: { symbol: "R$", name: "Brazilian real", plural: "Brazilian reais", defaultRate: 6.951 },
  JPY: { symbol: "¥", name: "Japanese yen", plural: "Japanese yen", defaultRate: 215.2353 },
  MXN: { symbol: "MX$", name: "Mexican peso", plural: "Mexican pesos", defaultRate: 22.9244 },
  SAR: { symbol: "SAR", name: "Saudi riyal", plural: "Saudi riyals", defaultRate: 5.0537 },
  CHF: { symbol: "CHF", name: "Swiss franc", plural: "Swiss francs", defaultRate: 1.0982 },
  TRY: { symbol: "₺", name: "Turkish lira", plural: "Turkish lira", defaultRate: 65.0793 },
};

export const CURRENCY_CODES = Object.keys(CURRENCIES) as Currency[];

/** The Settings dropdown's options, in `CURRENCIES` order: "€  Euro", "CHF  Swiss franc". */
export const CURRENCY_OPTIONS: { value: Currency; label: string }[] = CURRENCY_CODES.map((c) => ({
  value: c,
  label: `${CURRENCIES[c].symbol}  ${CURRENCIES[c].name}`,
}));

/** Localized Settings dropdown options in `CURRENCIES` order. */
export function currencyOptions(): { value: Currency; label: string }[] {
  return CURRENCY_CODES.map((c) => ({
    value: c,
    label: `${CURRENCIES[c].symbol}  ${t(`money.currencies.${c}.name`)}`,
  }));
}

export function currencyPlural(c: Currency): string {
  return t(`money.currencies.${c}.plural`);
}

/** The line under Currency in Settings: the game's rate for the chosen currency, "£1 = €1.1641 in the game". */
export function currencyHint(c: Currency): string {
  if (c === "GBP") return t("money.currencyHintGbp");
  const rate = CURRENCIES[c].defaultRate;
  const shown = rate >= 100 ? rate.toFixed(2) : String(rate);
  return t("money.currencyHintRate", { prefix: currencyPrefix(c), rate: shown });
}

/** A currency's symbol as it goes before a figure: "€", "R$", "CHF " (a space after one that ends in a letter). */
export function currencyPrefix(c: Currency): string {
  const s = CURRENCIES[c].symbol;
  return /[A-Za-z]$/.test(s) ? `${s} ` : s;
}

/** The game stores wages per week; like the game, the app can show them per week, month or year. */
export type WagePeriod = "week" | "month" | "year";

export const WAGE_PERIODS: Record<WagePeriod, { name: string; suffix: string; perWeek: number }> = {
  week: { name: "Per week", suffix: "/wk", perWeek: 1 },
  month: { name: "Per month", suffix: "/mo", perWeek: 52 / 12 },
  year: { name: "Per year", suffix: "/yr", perWeek: 52 },
};

export const WAGE_PERIOD_CODES = Object.keys(WAGE_PERIODS) as WagePeriod[];

export function wagePeriodName(p: WagePeriod): string {
  return t(`money.wagePeriods.${p}.name`);
}

export function wagePeriodSuffix(p: WagePeriod): string {
  return t(`money.wagePeriods.${p}.suffix`);
}

export function isWagePeriod(s: string | null | undefined): s is WagePeriod {
  return s === "week" || s === "month" || s === "year";
}

export interface MoneySetting {
  currency: Currency;
  /** Units of each currency per pound (the game's rates). GBP is always 1; a missing one uses `CURRENCIES`. */
  rates: Partial<Record<Currency, number>>;
  /** How wages are shown and typed. Values are always stored per week. */
  period: WagePeriod;
}

export const DEFAULT_MONEY: MoneySetting = {
  currency: "EUR",
  rates: Object.fromEntries(CURRENCY_CODES.map((c) => [c, CURRENCIES[c].defaultRate])) as Record<Currency, number>,
  period: "week",
};

export function isCurrency(s: string | null | undefined): s is Currency {
  return s != null && Object.prototype.hasOwnProperty.call(CURRENCIES, s);
}

/** Reads the settings the app stores (`currency`, `wage_period`), falling back to defaults. Rates are always the
 * game's: older versions saved `rate.EUR` / `rate.USD`, which are ignored so a corrected rate reaches everyone. */
export function moneyFromSettings(get: (key: string) => string | null | undefined): MoneySetting {
  const currency = get("currency");
  return {
    currency: isCurrency(currency) ? currency : DEFAULT_MONEY.currency,
    rates: DEFAULT_MONEY.rates,
    period: isWagePeriod(get("wage_period")) ? (get("wage_period") as WagePeriod) : DEFAULT_MONEY.period,
  };
}

export function convert(pounds: number, m: MoneySetting): number {
  return pounds * (m.rates[m.currency] ?? CURRENCIES[m.currency].defaultRate);
}

/** Units of the chosen currency per stored pound for a field: wages also follow the chosen period. */
export function unitsPerPound(key: string, m: MoneySetting): number {
  return convert(1, m) * (key === "wage" ? WAGE_PERIODS[m.period].perWeek : 1);
}

function trim(n: number): string {
  return n.toFixed(1).replace(/\.0$/, "");
}

/** The way FM abbreviates, with one decimal on millions so close values differ: 950, 1.7K, 12K, 350K, 1.6M, 169.4M. */
export function abbreviate(n: number): string {
  const a = Math.abs(n);
  if (a < 999.5) return String(Math.round(n));
  if (a < 10_000) return `${trim(n / 1_000)}K`;
  if (a < 999_500) return `${Math.round(n / 1_000)}K`;
  if (a < 999_950_000) return `${trim(n / 1_000_000)}M`;
  return `${trim(n / 1_000_000_000)}B`;
}

/** Stored pounds in the chosen currency, abbreviated: "€1.7K", "-€5M". */
export function formatMoney(pounds: number, m: MoneySetting): string {
  const v = convert(pounds, m);
  const sign = v < 0 ? "-" : "";
  return `${sign}${currencyPrefix(m.currency)}${abbreviate(Math.abs(v))}`;
}

/** A stored weekly wage in the chosen currency and period, abbreviated: "€7.4K". */
export function formatWage(weeklyPounds: number, m: MoneySetting): string {
  const v = weeklyPounds * unitsPerPound("wage", m);
  const sign = v < 0 ? "-" : "";
  return `${sign}${currencyPrefix(m.currency)}${abbreviate(Math.abs(v))}`;
}

/** The stored amount exactly, in pounds: "£1,500", "-£1,500". */
export function formatPounds(pounds: number): string {
  const rounded = Math.round(pounds);
  const sign = rounded < 0 ? "-" : "";
  return `${sign}£${Math.abs(rounded).toLocaleString("en-GB")}`;
}
