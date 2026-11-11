import { useApp } from "../lib/context";
import { GENDERS, GENDER_CODES } from "../lib/gender";
import { CURRENCIES, CURRENCY_CODES, WAGE_PERIODS, WAGE_PERIOD_CODES } from "../lib/money";
import { Dropdown } from "./Dropdown";

/** Money is stored in pounds; this is how the user wants to see it. The rate field is hidden: the stored or default rate is used. */
export function CurrencyPicker() {
  const { money, setMoney, gender, setGender } = useApp();

  return (
    <div className="currency">
      <Dropdown
        label="Currency"
        width="6.5rem"
        value={money.currency}
        options={CURRENCY_CODES.map((c) => ({ value: c, label: `${CURRENCIES[c].symbol} ${c}` }))}
        onChange={(currency) => setMoney({ ...money, currency })}
      />
      <Dropdown
        label="Wages"
        width="8rem"
        value={money.period}
        options={WAGE_PERIOD_CODES.map((p) => ({ value: p, label: WAGE_PERIODS[p].name }))}
        onChange={(period) => setMoney({ ...money, period })}
      />
      <Dropdown
        label="Gender"
        width="6.5rem"
        value={gender}
        options={GENDER_CODES.map((g) => ({ value: g, label: GENDERS[g] }))}
        onChange={setGender}
      />
    </div>
  );
}
