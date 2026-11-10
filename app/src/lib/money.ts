// Money. The database stores whole pounds exactly as the game does; what the user sees is a chosen
// currency at a rate they can edit (the game's own exchange rate is not read).

export type Currency = "GBP" | "EUR" | "USD";

export const CURRENCIES: Record<Currency, { symbol: string; name: string; defaultRate: number }> = {
  GBP: { symbol: "£", name: "Pound", defaultRate: 1 },
  EUR: { symbol: "€", name: "Euro", defaultRate: 1.15 },
  USD: { symbol: "$", name: "US dollar", defaultRate: 1.32 },
};

export const CURRENCY_CODES = Object.keys(CURRENCIES) as Currency[];

export interface MoneySetting {
  currency: Currency;
  /** Units of each currency per pound. GBP is always 1. */
  rates: Record<Currency, number>;
}

export const DEFAULT_MONEY: MoneySetting = {
  currency: "EUR",
  rates: { GBP: 1, EUR: CURRENCIES.EUR.defaultRate, USD: CURRENCIES.USD.defaultRate },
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
  };
}

export function convert(pounds: number, m: MoneySetting): number {
  return pounds * m.rates[m.currency];
}

function trim(n: number): string {
  return n.toFixed(1).replace(/\.0$/, "");
}

/** The way FM abbreviates: 950, 1.7K, 12K, 350K, 1.6M, 169M. */
export function abbreviate(n: number): string {
  const a = Math.abs(n);
  if (a < 1_000) return String(Math.round(n));
  if (a < 10_000) return `${trim(n / 1_000)}K`;
  if (a < 1_000_000) return `${Math.round(n / 1_000)}K`;
  if (a < 10_000_000) return `${trim(n / 1_000_000)}M`;
  if (a < 1_000_000_000) return `${Math.round(n / 1_000_000)}M`;
  return `${trim(n / 1_000_000_000)}B`;
}

/** Stored pounds in the chosen currency, abbreviated: "€1.7K". */
export function formatMoney(pounds: number, m: MoneySetting): string {
  return `${CURRENCIES[m.currency].symbol}${abbreviate(convert(pounds, m))}`;
}

/** The stored amount exactly, in pounds: "£1,500". */
export function formatPounds(pounds: number): string {
  return `£${Math.round(pounds).toLocaleString("en-GB")}`;
}
