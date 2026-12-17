// Internationalization setup (`i18next` + `react-i18next`).
// English (`en`) is the source of truth and fallback locale.
// Supported target locales are defined in `docs/localization.md`.

import i18n from "i18next";
import { initReactI18next, useTranslation } from "react-i18next";
import enCommon from "./locales/en/common.json";
import enScreens from "./locales/en/screens.json";
import enFm from "./locales/en/fm.json";
import esCommon from "./locales/es/common.json";
import esScreens from "./locales/es/screens.json";
import esFm from "./locales/es/fm.json";
import ptCommon from "./locales/pt/common.json";
import ptScreens from "./locales/pt/screens.json";
import ptFm from "./locales/pt/fm.json";
import frCommon from "./locales/fr/common.json";
import frScreens from "./locales/fr/screens.json";
import frFm from "./locales/fr/fm.json";
import deCommon from "./locales/de/common.json";
import deScreens from "./locales/de/screens.json";
import deFm from "./locales/de/fm.json";

export const LOCALES = ["en", "es", "pt", "fr", "de"] as const;
export type Locale = (typeof LOCALES)[number];

/** Locales currently bundled with complete translations and offered in Settings. */
export const AVAILABLE_LOCALES: readonly Locale[] = LOCALES;

export const DEFAULT_LOCALE: Locale = "en";

/** SQLite `setting` table key for the chosen UI language. */
export const LANGUAGE_SETTING_KEY = "language";
const STORAGE_KEY = "fm.language";

export interface LocaleMeta {
  code: Locale;
  /** Native language name shown in the Language dropdown. */
  nativeName: string;
  /** BCP-47 tag used for `Intl.NumberFormat` / `Intl.DateTimeFormat`. */
  intl: string;
}

export const LOCALE_META: Record<Locale, LocaleMeta> = {
  en: { code: "en", nativeName: "English", intl: "en-GB" },
  es: { code: "es", nativeName: "Español", intl: "es-ES" },
  pt: { code: "pt", nativeName: "Português", intl: "pt-PT" },
  fr: { code: "fr", nativeName: "Français", intl: "fr-FR" },
  de: { code: "de", nativeName: "Deutsch", intl: "de-DE" },
};

export const LANGUAGE_OPTIONS: { value: Locale; label: string }[] = AVAILABLE_LOCALES.map((code) => ({
  value: code,
  label: LOCALE_META[code].nativeName,
}));

export const RESOURCES = {
  en: {
    common: enCommon,
    screens: enScreens,
    fm: enFm,
  },
  es: {
    common: esCommon,
    screens: esScreens,
    fm: esFm,
  },
  pt: {
    common: ptCommon,
    screens: ptScreens,
    fm: ptFm,
  },
  fr: {
    common: frCommon,
    screens: frScreens,
    fm: frFm,
  },
  de: {
    common: deCommon,
    screens: deScreens,
    fm: deFm,
  },
} as const;

export function isLocale(v: unknown): v is Locale {
  return typeof v === "string" && (LOCALES as readonly string[]).includes(v);
}

export function isAvailableLocale(v: unknown): v is Locale {
  return typeof v === "string" && (AVAILABLE_LOCALES as readonly string[]).includes(v);
}

/** Matches `navigator.language` (e.g. `"es-MX"` -> `"es"`) against available locales, else `DEFAULT_LOCALE`. */
export function detectSystemLocale(navLang?: string | null): Locale {
  const raw = navLang ?? (typeof navigator !== "undefined" ? navigator.language : null);
  if (!raw) return DEFAULT_LOCALE;
  const base = raw.toLowerCase().split("-")[0];
  return isAvailableLocale(base) ? base : DEFAULT_LOCALE;
}

export function loadStoredLocale(): Locale {
  try {
    const raw = typeof localStorage !== "undefined" ? localStorage.getItem(STORAGE_KEY) : null;
    if (isAvailableLocale(raw)) return raw;
  } catch {
    /* ignore storage errors */
  }
  return detectSystemLocale();
}

export function saveStoredLocale(locale: Locale): void {
  try {
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(STORAGE_KEY, locale);
    }
  } catch {
    /* ignore storage errors */
  }
}

export function applyDocumentLang(locale: Locale): void {
  if (typeof document !== "undefined") {
    document.documentElement.lang = locale;
  }
}

const initialLocale = loadStoredLocale();

if (!i18n.isInitialized) {
  void i18n.use(initReactI18next).init({
    resources: RESOURCES,
    lng: initialLocale,
    fallbackLng: DEFAULT_LOCALE,
    defaultNS: "common",
    ns: ["common", "screens", "fm"],
    interpolation: {
      escapeValue: false,
    },
    returnNull: false,
  });
}

applyDocumentLang(initialLocale);

export function currentLocale(): Locale {
  const lng = i18n.language;
  return isAvailableLocale(lng) ? lng : DEFAULT_LOCALE;
}

export function currentIntlLocale(): string {
  return LOCALE_META[currentLocale()].intl;
}

export function setLocale(locale: Locale): void {
  const next = isAvailableLocale(locale) ? locale : DEFAULT_LOCALE;
  saveStoredLocale(next);
  applyDocumentLang(next);
  if (i18n.language !== next) {
    void i18n.changeLanguage(next);
  }
}

/** Direct translation helper for non-React `.ts` modules. */
export const t = i18n.t.bind(i18n);

export { i18n, useTranslation };
