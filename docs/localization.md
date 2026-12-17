# Localization Plan

Last updated: 2026-12-17  
Scope: Desktop app (`app/` + Rust user-facing messages in `crates/fm-sync` and `app/src-tauri`). The website (`site/`) is out of scope for now.

## Target Languages

- **English (`en`)** — source of truth and fallback locale.
- **Spanish (`es`)**
- **Portuguese (`pt`)**
- **French (`fr`)**
- **German (`de`)**

All five use Latin script and work out of the box with the bundled fonts (`Hanken Grotesk` and `Sofia Sans Condensed`). Future non-Latin locales (e.g. `zh-CN`, `ko`, `ja`) will add system font fallbacks; RTL locales would add directional layout rules.

## Design Decisions

1. **Search-box query syntax stays English-only for now.**  
   Canonical filter keywords (`pa`, `age`, `fin`, `pos`, `st`, `listed`, `trait`, `col`, etc. in `app/src/lib/command.ts`) remain English across all locales. This avoids abbreviation collisions across languages and guarantees saved queries never break when switching languages.
2. **Game data is already localized by FM.**  
   Player, staff, club, nation, competition, and injury names are read from game memory in whatever language the user runs FM in and are never translated by the app.
3. **Clean-room FM domain glossary.**  
   Sports Interactive's localization files are never copied or redistributed in this repository. Instead, the ~200–250 FM domain terms (attributes, positions, roles, player traits, staff jobs, club/facility level words, personalities, national team types) live in our own MIT-licensed `fm.json` per locale, keyed by the codebase's existing stable IDs (`finishing`, `runs_with_ball_often`, role keys, etc.), and cross-checked directly against FM27's UI by switching language in-game.
4. **Locale persistence.**  
   Stored in the `setting` SQLite table under key `language` (`en` | `es` | `pt` | `fr` | `de`), mirrored in `localStorage` (`fm.language`) so the very first paint before async settings load uses the right language with no flicker. Defaults to matching the system locale if supported, otherwise `en`. Changed in **Settings → General → Language**.
5. **Locale-aware formatting.**  
   Numbers, dates, month-years, scan timestamps, durations, and currency formatting in `app/src/lib/format.ts` and `app/src/lib/money.ts` use the active locale via `Intl.NumberFormat` / `Intl.DateTimeFormat` (with explicit English fallback for unit tests when no locale is passed).
6. **Rust user-facing messages.**  
   `ScanWarning` in `crates/fm-sync/src/warnings.rs` and scan/sync status messages emit optional structured codes + parameters alongside the English fallback text, so the frontend translates new warnings while older scans stored in SQLite still render cleanly.

## Locale File Layout

```text
app/src/i18n/
  index.ts            # i18next initialization, locale types, helpers
  locales/
    en/
      common.json     # navigation, top bar, buttons, modals, settings, scan bar, tips, errors
      screens.json    # Players, Staff, Clubs, Squad, Shortlists, Compare, Database, Profiles
      fm.json         # FM domain glossary: attributes, positions, roles, traits, jobs, club levels, personalities
    es/ ...
    pt/ ...
    fr/ ...
    de/ ...
```

## Rollout Plan

### PR 1 — Foundation + English extraction (`feat/i18n-foundation`)
- Install `i18next` and `react-i18next` in `app/`.
- Add `app/src/i18n/` with typed `Locale` (`en`, `es`, `pt`, `fr`, `de`), persistence, and `useTranslation` helpers.
- Add **Language** dropdown to **Settings → General** (showing available locales; initially English until PR 2 lands the translations, or wired cleanly to `SUPPORTED_LOCALES`).
- Make `format.ts` and `money.ts` locale-aware.
- Add structured warning codes to `crates/fm-sync/src/warnings.rs` and translate them in the frontend.
- Extract frontend strings into `app/src/i18n/locales/en/{common,screens,fm}.json`.
- Add Vitest parity tests checking key completeness and interpolation placeholder parity across all registered locales.
- Verify zero regressions in English (`cargo test --workspace`, `npm test`, `npm run build`).

### PR 2 — Translations + FM27 UI glossary verification (`feat/i18n-locales`)
- Author `es`, `pt`, `fr`, and `de` across `common.json`, `screens.json`, and `fm.json`.
- Cross-check `fm.json` domain terms against FM27's UI by switching language in-game for any ambiguous attributes, roles, traits, or club-level labels.
- Verify 100% key and placeholder parity via Vitest.

### PR 3 (or combined with PR 2) — Live UI layout check
- Run the desktop app against a scratch copy of `fm-companion.db` (`windows-ui-check`) in German (longest strings) and Spanish/Portuguese/French.
- Screenshot key screens (Players, Player Profile, Squad, Clubs, Settings) and fix any clipped buttons, headers, or filter labels.
