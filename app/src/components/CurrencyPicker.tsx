import { useApp } from "../lib/context";
import { GENDERS, GENDER_CODES, isGender } from "../lib/gender";
import { CURRENCIES, CURRENCY_CODES, WAGE_PERIODS, WAGE_PERIOD_CODES, isCurrency, isWagePeriod } from "../lib/money";

/** Money is stored in pounds; this is how the user wants to see it. The rate field is hidden: the stored or default rate is used. */
export function CurrencyPicker() {
  const { money, setMoney, gender, setGender } = useApp();

  return (
    <div className="currency">
      <label htmlFor="currency">Currency</label>
      <select
        id="currency"
        value={money.currency}
        onChange={(e) => {
          if (isCurrency(e.target.value)) setMoney({ ...money, currency: e.target.value });
        }}
      >
        {CURRENCY_CODES.map((c) => (
          <option key={c} value={c}>
            {CURRENCIES[c].symbol} {c}
          </option>
        ))}
      </select>
      <label htmlFor="wage-period">Wages</label>
      <select
        id="wage-period"
        value={money.period}
        onChange={(e) => {
          if (isWagePeriod(e.target.value)) setMoney({ ...money, period: e.target.value });
        }}
      >
        {WAGE_PERIOD_CODES.map((p) => (
          <option key={p} value={p}>
            {WAGE_PERIODS[p].name}
          </option>
        ))}
      </select>
      <label htmlFor="gender">Gender</label>
      <select id="gender" value={gender} onChange={(e) => isGender(e.target.value) && setGender(e.target.value)}>
        {GENDER_CODES.map((g) => (
          <option key={g} value={g}>
            {GENDERS[g]}
          </option>
        ))}
      </select>
    </div>
  );
}
