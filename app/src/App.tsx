import { useState } from "react";
import { ScanBar } from "./components/ScanBar";
import { AppProvider, useApp } from "./lib/context";
import { CURRENCIES, CURRENCY_CODES, isCurrency, parseRate } from "./lib/money";
import { Players } from "./views/Players";
import { Summary } from "./views/Summary";
import { Verify } from "./views/Verify";

type View = "summary" | "players" | "verify";

export function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}

function Shell() {
  const [view, setView] = useState<View>("summary");
  return (
    <>
      <header className="topbar">
        <div className="topbar-inner">
          <strong className="brand">FM Companion</strong>
          <nav aria-label="Main">
            <button className={view === "summary" ? "tab active" : "tab"} onClick={() => setView("summary")}>
              Summary
            </button>
            <button className={view === "players" ? "tab active" : "tab"} onClick={() => setView("players")}>
              Players
            </button>
            <button className={view === "verify" ? "tab active" : "tab"} onClick={() => setView("verify")}>
              Verify
            </button>
          </nav>
          <CurrencyPicker />
        </div>
      </header>
      <ScanBar />
      <main className="page">
        {view === "summary" && <Summary />}
        {/* kept mounted, so the filters and the page survive a visit to another tab */}
        <div hidden={view !== "players"}>
          <Players />
        </div>
        {view === "verify" && <Verify />}
      </main>
    </>
  );
}

/** Money is stored in pounds; this is how the user wants to see it. The rate is theirs to set. */
function CurrencyPicker() {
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
          <label htmlFor="rate" className="muted">
            per £1
          </label>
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
