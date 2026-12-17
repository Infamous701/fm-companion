// What every screen needs: the money setting and which fields are still unverified.

import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import type { LayoutStatus, ScanStatus } from "../bindings";
import { api } from "./api";
import { DEFAULT_MONEY, moneyFromSettings, type MoneySetting } from "./money";
import { DEFAULT_GENDER, isGender, type Gender } from "./gender";
import { Unverified } from "./unverified";
import { CONFIRM_CLOSE_KEY, confirmCloseFromSetting } from "./closeConfirm";
import {
  DEFAULT_LOCALE,
  LANGUAGE_SETTING_KEY,
  currentLocale,
  isAvailableLocale,
  setLocale,
  type Locale,
} from "../i18n";

interface AppContextValue {
  language: Locale;
  setLanguage: (l: Locale) => void;
  money: MoneySetting;
  setMoney: (m: MoneySetting) => void;
  /** Whose records every list shows. */
  gender: Gender;
  setGender: (g: Gender) => void;
  /** Club badges, flags and league logos across the app (Settings; on unless turned off). */
  listBadges: boolean;
  setListBadges: (on: boolean) => void;
  /** Player and staff photos across profiles, lists, squads and search (Settings; on unless turned off). */
  listPhotos: boolean;
  setListPhotos: (on: boolean) => void;
  /** Ask "Close FM Companion?" before the window closes (Settings; on unless turned off). */
  confirmClose: boolean;
  setConfirmClose: (on: boolean) => void;
  unverified: Unverified;
  layout: LayoutStatus | null;
  /** What the scan of the game is doing, and how the last one ended. */
  scan: ScanStatus | null;
  /** Starts a scan of the game now (the app also scans when it opens). */
  rescan: () => void;
  /** Goes up whenever a scan has stored new data, so screens read it again. */
  dataVersion: number;
  /** Bumps `dataVersion` after an in-app database change (like merging saves) so every screen reloads. */
  refreshData: () => void;
  /** The saved settings have been read (or could not be, and the defaults apply): the start screen waits for it. */
  settingsLoaded: boolean;
}

const AppContext = createContext<AppContextValue>({
  language: DEFAULT_LOCALE,
  setLanguage: () => {},
  money: DEFAULT_MONEY,
  setMoney: () => {},
  gender: DEFAULT_GENDER,
  setGender: () => {},
  listBadges: true,
  setListBadges: () => {},
  listPhotos: true,
  setListPhotos: () => {},
  confirmClose: true,
  setConfirmClose: () => {},
  unverified: new Unverified([]),
  layout: null,
  scan: null,
  rescan: () => {},
  dataVersion: 0,
  refreshData: () => {},
  settingsLoaded: false,
});

export function useApp(): AppContextValue {
  return useContext(AppContext);
}

export function AppProvider({ children }: { children: ReactNode }) {
  const [language, setLanguageState] = useState<Locale>(() => currentLocale());
  const [money, setMoneyState] = useState<MoneySetting>(DEFAULT_MONEY);
  const [gender, setGenderState] = useState<Gender>(DEFAULT_GENDER);
  const [listBadges, setListBadgesState] = useState(true);
  const [listPhotos, setListPhotosState] = useState(true);
  const [confirmClose, setConfirmCloseState] = useState(true);
  const [layout, setLayout] = useState<LayoutStatus | null>(null);
  const [scan, setScan] = useState<ScanStatus | null>(null);
  const [dataVersion, setDataVersion] = useState(0);
  const [settingsLoaded, setSettingsLoaded] = useState(false);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const keys = ["currency", "wage_period"];
        const values = new Map<string, string | null>();
        for (const k of keys) values.set(k, await api.settingGet(k));
        if (!cancelled) setMoneyState(moneyFromSettings((k) => values.get(k)));
        const g = await api.settingGet("gender");
        if (!cancelled && isGender(g)) setGenderState(g);
        const b = await api.settingGet("list_badges");
        if (!cancelled && b === "off") setListBadgesState(false);
        const ph = await api.settingGet("list_photos");
        if (!cancelled && ph === "off") setListPhotosState(false);
        const cc = await api.settingGet(CONFIRM_CLOSE_KEY);
        if (!cancelled) setConfirmCloseState(confirmCloseFromSetting(cc));
        const lang = await api.settingGet(LANGUAGE_SETTING_KEY);
        if (!cancelled && isAvailableLocale(lang)) {
          setLocale(lang);
          setLanguageState(lang);
        }
      } catch {
        /* settings are a convenience: the defaults are fine if they cannot be read */
      }
      if (!cancelled) setSettingsLoaded(true);
      try {
        const l = await api.layoutStatus();
        if (!cancelled) setLayout(l);
      } catch {
        /* without layout information no unverified badges are shown */
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  // The scan: its status now, then every change the app pushes. A scan that ends with new data
  // makes every screen read again.
  useEffect(() => {
    let cancelled = false;
    let wasRunning = false;
    const apply = (s: ScanStatus) => {
      if (cancelled) return;
      setScan(s);
      if (wasRunning && !s.running && s.last?.kind === "done") {
        setDataVersion((v) => v + 1);
        api.layoutStatus().then((l) => !cancelled && setLayout(l)).catch(() => {});
      }
      wasRunning = s.running;
    };
    const unlisten = listen<ScanStatus>("scan-status", (e) => apply(e.payload));
    api.scanStatus().then(apply).catch(() => {});
    return () => {
      cancelled = true;
      void unlisten.then((f) => f()).catch(() => {});
    };
  }, []);

  const rescan = useCallback(() => {
    api.scanStart().catch(() => {});
  }, []);
  const refreshData = useCallback(() => {
    setDataVersion((v) => v + 1);
  }, []);

  const setMoney = useCallback((m: MoneySetting) => {
    setMoneyState(m);
    void (async () => {
      try {
        await api.settingSet("currency", m.currency);
        await api.settingSet("wage_period", m.period);
      } catch {
        /* not saved: it applies for this session */
      }
    })();
  }, []);

  const setListBadges = useCallback((on: boolean) => {
    setListBadgesState(on);
    api.settingSet("list_badges", on ? "on" : "off").catch(() => {
      /* not saved: it applies for this session */
    });
  }, []);

  const setListPhotos = useCallback((on: boolean) => {
    setListPhotosState(on);
    api.settingSet("list_photos", on ? "on" : "off").catch(() => {
      /* not saved: it applies for this session */
    });
  }, []);

  const setConfirmClose = useCallback((on: boolean) => {
    setConfirmCloseState(on);
    api.settingSet(CONFIRM_CLOSE_KEY, on ? "on" : "off").catch(() => {
      /* not saved: it applies for this session */
    });
  }, []);

  const setGender = useCallback((g: Gender) => {
    setGenderState(g);
    api.settingSet("gender", g).catch(() => {
      /* not saved: it applies for this session */
    });
  }, []);

  const setLanguage = useCallback((l: Locale) => {
    setLocale(l);
    setLanguageState(l);
    api.settingSet(LANGUAGE_SETTING_KEY, l).catch(() => {
      /* not saved: it applies for this session */
    });
  }, []);

  const unverified = useMemo(() => new Unverified(layout?.unverified ?? []), [layout]);
  const value = useMemo(
    () => ({ language, setLanguage, money, setMoney, gender, setGender, listBadges, setListBadges, listPhotos, setListPhotos, confirmClose, setConfirmClose, unverified, layout, scan, rescan, dataVersion, refreshData, settingsLoaded }),
    [language, setLanguage, money, setMoney, gender, setGender, listBadges, setListBadges, listPhotos, setListPhotos, confirmClose, setConfirmClose, unverified, layout, scan, rescan, dataVersion, refreshData, settingsLoaded],
  );
  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}
