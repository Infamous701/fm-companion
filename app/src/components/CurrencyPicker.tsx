import { useState } from "react";
import { useApp } from "../lib/context";
import { CURRENCIES, CURRENCY_CODES, isCurrency, parseRate } from "../lib/money";

/** Money is stored in pounds; this is how the user wants to see it. The rate is theirs to set. */
export function CurrencyPicker() {
  const { money, setMoney } = useApp();
  const [text, setText] = useState<string | null>(null);
  const rate = money.rates[money.currency];

  return (
    <div className="currency">
      <label htmlFor="currency">Money in</label>
      <select
        id="currency"
        value={money.currency}
        onChange={(e) => {
          if (isCurrency(e.target.value)) setMoney({ ...money, currency: e.target.value });
          setText(null);
        }}
      >
        {CURRENCY_CODES.map((c) => (
          <option key={c} value={c}>
            {CURRENCIES[c].symbol} {c}
          </option>
        ))}
      </select>
      {money.currency !== "GBP" && (
        <>
          <label htmlFor="rate">per £1</label>
          <input
            id="rate"
            className="rate"
            inputMode="decimal"
            value={text ?? String(rate)}
            aria-invalid={text !== null && parseRate(text) === null}
            onChange={(e) => setText(e.target.value)}
            onBlur={() => {
              const r = text === null ? null : parseRate(text);
              if (r !== null) setMoney({ ...money, rates: { ...money.rates, [money.currency]: r } });
              setText(null);
            }}
          />
        </>
      )}
    </div>
  );
}
