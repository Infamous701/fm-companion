// What every screen needs: the money setting and which fields are still unverified.

import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import type { LayoutStatus } from "../bindings";
import { api } from "./api";
import { CURRENCY_CODES, DEFAULT_MONEY, moneyFromSettings, type MoneySetting } from "./money";
import { Unverified } from "./unverified";

interface AppContextValue {
  money: MoneySetting;
  setMoney: (m: MoneySetting) => void;
  unverified: Unverified;
  layout: LayoutStatus | null;
}

const AppContext = createContext<AppContextValue>({
  money: DEFAULT_MONEY,
  setMoney: () => {},
  unverified: new Unverified([]),
  layout: null,
});

export function useApp(): AppContextValue {
  return useContext(AppContext);
}

export function AppProvider({ children }: { children: ReactNode }) {
  const [money, setMoneyState] = useState<MoneySetting>(DEFAULT_MONEY);
  const [layout, setLayout] = useState<LayoutStatus | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const keys = ["currency", ...CURRENCY_CODES.filter((c) => c !== "GBP").map((c) => `rate.${c}`)];
        const values = new Map<string, string | null>();
        for (const k of keys) values.set(k, await api.settingGet(k));
        if (!cancelled) setMoneyState(moneyFromSettings((k) => values.get(k)));
      } catch {
        /* settings are a convenience: the defaults are fine if they cannot be read */
      }
      try {
        const l = await api.layoutStatus();
        if (!cancelled) setLayout(l);
      } catch {
        /* the Verify screen shows its own message when there is no layout information */
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const setMoney = useCallback((m: MoneySetting) => {
    setMoneyState(m);
    void (async () => {
      try {
        await api.settingSet("currency", m.currency);
        for (const c of CURRENCY_CODES) if (c !== "GBP") await api.settingSet(`rate.${c}`, String(m.rates[c]));
      } catch {
        /* not saved: it applies for this session */
      }
    })();
  }, []);

  const unverified = useMemo(() => new Unverified(layout?.unverified ?? []), [layout]);
  const value = useMemo(() => ({ money, setMoney, unverified, layout }), [money, setMoney, unverified, layout]);
  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}
