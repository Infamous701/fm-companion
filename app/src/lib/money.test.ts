import { describe, expect, it } from "vitest";
import {
  abbreviate,
  DEFAULT_MONEY,
  formatMoney,
  formatWage,
  unitsPerPound,
  formatPounds,
  moneyFromSettings,
  CURRENCY_CODES,
  CURRENCY_OPTIONS,
  currencyHint,
  isCurrency,
  type MoneySetting,
} from "./money";

const eur: MoneySetting = { currency: "EUR", rates: { GBP: 1, EUR: 1.13, USD: 1.32 }, period: "week" };
const gbp: MoneySetting = { ...eur, currency: "GBP" };
const usd: MoneySetting = { ...eur, currency: "USD" };

describe("money", () => {
  it("abbreviates the way FM does", () => {
    expect(abbreviate(0)).toBe("0");
    expect(abbreviate(950)).toBe("950");
    expect(abbreviate(1_700)).toBe("1.7K");
    expect(abbreviate(2_000)).toBe("2K");
    expect(abbreviate(12_400)).toBe("12K");
    expect(abbreviate(350_000)).toBe("350K");
    expect(abbreviate(1_600_000)).toBe("1.6M");
    expect(abbreviate(169_000_000)).toBe("169M");
    // one decimal on millions, so two close values differ: €324.3M and €323.9M, not both €324M
    expect(abbreviate(324_320_000)).toBe("324.3M");
    expect(abbreviate(323_920_000)).toBe("323.9M");
    expect(abbreviate(86_640_000)).toBe("86.6M");
    expect(abbreviate(2_400_000_000)).toBe("2.4B");
    // boundary rounding: never emit "1000K" or "1000M"
    expect(abbreviate(999.6)).toBe("1K");
    expect(abbreviate(999_975.6)).toBe("1M");
    expect(abbreviate(999_940_000)).toBe("999.9M");
    expect(abbreviate(999_960_000)).toBe("1B");
  });

  it("converts stored pounds at the chosen rate", () => {
    // the figures from the game checks: a stored 1,500 shows as about 1.7K euros
    expect(formatMoney(1500, eur)).toBe("€1.7K");
    expect(formatMoney(945, eur)).toBe("€1.1K");
    expect(formatMoney(945, gbp)).toBe("£945");
    expect(formatMoney(945, usd)).toBe("$1.2K");
    expect(formatMoney(161_577_216, eur)).toBe("€182.6M");
    expect(formatMoney(0, eur)).toBe("€0");
    expect(formatMoney(-5_000_000, gbp)).toBe("-£5M");
    expect(formatMoney(-4_424_779, eur)).toBe("-€5M");
  });

  it("shows the stored amount exactly", () => {
    expect(formatPounds(1500)).toBe("£1,500");
    expect(formatPounds(576_610)).toBe("£576,610");
    expect(formatPounds(-1500)).toBe("-£1,500");
  });

  it("reads the stored settings, with defaults for anything missing or broken, and always the game's rates", () => {
    expect(moneyFromSettings(() => null)).toEqual(DEFAULT_MONEY);
    const s = moneyFromSettings((k) => ({ currency: "USD", "rate.USD": "1.4", "rate.EUR": "nope" })[k]);
    expect(s.currency).toBe("USD");
    // rates saved by older versions are ignored
    expect(s.rates).toMatchObject({ GBP: 1, EUR: 1.1641, USD: 1.3476 });
    expect(moneyFromSettings((k) => (k === "currency" ? "YEN" : null)).currency).toBe(DEFAULT_MONEY.currency);
    expect(moneyFromSettings((k) => (k === "currency" ? "BRL" : null)).currency).toBe("BRL");
  });
});

describe("more currencies", () => {
  it("offers ten, the three most used first", () => {
    expect(CURRENCY_CODES).toHaveLength(10);
    expect(CURRENCY_CODES.slice(0, 3)).toEqual(["EUR", "GBP", "USD"]);
    expect(CURRENCY_OPTIONS.find((o) => o.value === "CHF")?.label).toBe("CHF  Swiss franc");
    expect(isCurrency("JPY")).toBe(true);
    expect(isCurrency("toString")).toBe(false);
  });

  it("converts at the game's rate, with a space after a lettered symbol", () => {
    const m = (currency: MoneySetting["currency"]): MoneySetting => ({ ...DEFAULT_MONEY, currency });
    expect(formatMoney(1_000_000, m("BRL"))).toBe("R$7M");
    expect(formatMoney(1_000_000, m("CHF"))).toBe("CHF 1.1M");
    expect(formatMoney(1_000_000, m("JPY"))).toBe("¥215.2M");
    expect(formatMoney(-1_000_000, m("SAR"))).toBe("-SAR 5.1M");
    // a fixture without the rate falls back to the game's
    expect(formatMoney(1_000_000, { ...eur, currency: "TRY" })).toBe("₺65.1M");
  });

  it("says the game's rate under the setting", () => {
    expect(currencyHint("GBP")).toBe("The game's own currency.");
    expect(currencyHint("EUR")).toBe("£1 = €1.1641 in the game.");
    expect(currencyHint("JPY")).toBe("£1 = ¥215.24 in the game.");
    expect(currencyHint("CHF")).toBe("£1 = CHF 1.0982 in the game.");
  });
});

describe("wage period", () => {
  const monthly: MoneySetting = { ...gbp, period: "month" };
  const yearly: MoneySetting = { ...gbp, period: "year" };
  it("shows a weekly wage per week, month or year", () => {
    expect(formatWage(10_000, gbp)).toBe("£10K");
    expect(formatWage(10_000, monthly)).toBe("£43K");
    expect(formatWage(10_000, yearly)).toBe("£520K");
  });
  it("leaves other money fields alone", () => {
    expect(unitsPerPound("value", yearly)).toBe(1);
    expect(unitsPerPound("wage", yearly)).toBe(52);
  });
});
