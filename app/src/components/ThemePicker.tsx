import { useRef, useState } from "react";
import { useTranslation } from "../i18n";
import { stepIndex } from "../lib/listNav";
import {
  DARK_THEMES,
  LIGHT_THEMES,
  pickPalette,
  systemPrefersLight,
  toggleAutoTheme,
  type DarkPalette,
  type LightPalette,
  type Palette,
  type ThemePrefs,
} from "../lib/theme";

const ALL_PALETTES = [...DARK_THEMES, ...LIGHT_THEMES] as const;

function paletteInfo(id: Palette) {
  return ALL_PALETTES.find((t) => t.id === id) ?? DARK_THEMES[0];
}

/** Compact mini window carrying its own `data-theme`, so every colour comes straight from tokens.css. */
function SwatchChip({ palette }: { palette: Palette }) {
  return (
    <span className="tp-sw-inner" data-theme={palette} aria-hidden="true">
      <span className="tp-sw-side" />
      <span className="tp-sw-main">
        <span className="tp-sw-dot" />
      </span>
    </span>
  );
}

/** Split mini window showing the user's chosen Dark + Light pair next to System (Auto). */
function PairWindow({ dark, light }: { dark: DarkPalette; light: LightPalette }) {
  return (
    <span className="tp-pair-win" aria-hidden="true">
      <span className="tp-pair-half" data-theme={dark}>
        <span className="tp-sw-dot" />
      </span>
      <span className="tp-pair-half" data-theme={light}>
        <span className="tp-sw-dot" />
      </span>
    </span>
  );
}

/**
 * Right-aligned compact theme picker in Settings -> Appearance:
 * - Left: "Theme" + live selection badge + short hint.
 * - Right (flush-aligned with Gender/Currency/Pictures):
 *   1) Unmistakable "System (Auto)" toggle switch (matching the Pictures switches) + pair preview.
 *   2) Compact Dark and Light swatch tracks aligned to the right edge.
 */
export function ThemePicker({ theme, onChange }: { theme: ThemePrefs; onChange: (t: ThemePrefs) => void }) {
  const { t } = useTranslation("screens");
  const [hovered, setHovered] = useState<Palette | null>(null);
  const darkBtns = useRef<(HTMLButtonElement | null)[]>([]);
  const lightBtns = useRef<(HTMLButtonElement | null)[]>([]);

  const badgeText = (() => {
    if (hovered) {
      const h = paletteInfo(hovered);
      return `${h.label} · ${h.hint}`;
    }
    if (theme.auto) {
      return `${t("themePicker.autoPrefix")} · ${paletteInfo(theme.dark).label} / ${paletteInfo(theme.light).label}`;
    }
    const cur = paletteInfo(theme.active);
    return `${cur.label} · ${cur.hint}`;
  })();

  const onTrackKeyDown = (
    e: React.KeyboardEvent,
    items: readonly { id: Palette }[],
    refs: React.MutableRefObject<(HTMLButtonElement | null)[]>,
  ) => {
    const key = e.key === "ArrowRight" ? "ArrowDown" : e.key === "ArrowLeft" ? "ArrowUp" : e.key;
    const at = refs.current.findIndex((el) => el === document.activeElement);
    const to = stepIndex(key, at < 0 ? 0 : at, items.length);
    if (to !== null) {
      e.preventDefault();
      const next = items[to];
      if (next) {
        onChange(pickPalette(theme, next.id));
        refs.current[to]?.focus();
      }
    }
  };

  return (
    <div className="set-row tp-row">
      <div className="set-text">
        <div className="set-title tp-title-row">
          <span>{t("themePicker.title")}</span>
          <span className="tp-badge">
            {badgeText}
          </span>
        </div>
        <div className="set-hint">
          {theme.auto ? t("themePicker.hintAuto") : t("themePicker.hintManual")}
        </div>
      </div>

      <div className="tp-right">
        <div className="tp-auto-row">
          <PairWindow dark={theme.dark} light={theme.light} />
          <span className={theme.auto ? "tp-auto-label on" : "tp-auto-label"}>
            {t("themePicker.systemAuto")}
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={theme.auto}
            aria-label={t("themePicker.systemAuto")}
            className="toggle-switch tp-auto-switch"
            onClick={() => onChange(toggleAutoTheme(theme, systemPrefersLight()))}
            title={t("themePicker.systemAutoTitle")}
          >
            <span className="toggle-thumb" aria-hidden="true" />
          </button>
        </div>

        <div className="tp-shelf">
          <span className="tp-track-label" id="tp-dark-lbl">
            {t("themePicker.dark")}
          </span>
          <div
            className="tp-swatches"
            role="radiogroup"
            aria-labelledby="tp-dark-lbl"
            onKeyDown={(e) => onTrackKeyDown(e, DARK_THEMES, darkBtns)}
          >
            {DARK_THEMES.map((t, i) => {
              const selected = theme.auto ? theme.dark === t.id : theme.active === t.id;
              return (
                <button
                  key={t.id}
                  ref={(el) => {
                    darkBtns.current[i] = el;
                  }}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  aria-label={`${t.label} (${t.hint})`}
                  title={`${t.label} — ${t.hint}`}
                  tabIndex={selected || (!theme.auto && i === 0 && theme.active !== DARK_THEMES.find((d) => d.id === theme.active)?.id) ? 0 : -1}
                  className={selected ? "tp-sw on" : "tp-sw"}
                  onClick={() => onChange(pickPalette(theme, t.id))}
                  onMouseEnter={() => setHovered(t.id)}
                  onMouseLeave={() => setHovered((h) => (h === t.id ? null : h))}
                  onFocus={() => setHovered(t.id)}
                  onBlur={() => setHovered((h) => (h === t.id ? null : h))}
                >
                  <SwatchChip palette={t.id} />
                </button>
              );
            })}
          </div>

          <span className="tp-track-label" id="tp-light-lbl">
            {t("themePicker.light")}
          </span>
          <div
            className="tp-swatches"
            role="radiogroup"
            aria-labelledby="tp-light-lbl"
            onKeyDown={(e) => onTrackKeyDown(e, LIGHT_THEMES, lightBtns)}
          >
            {LIGHT_THEMES.map((t, i) => {
              const selected = theme.auto ? theme.light === t.id : theme.active === t.id;
              return (
                <button
                  key={t.id}
                  ref={(el) => {
                    lightBtns.current[i] = el;
                  }}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  aria-label={`${t.label} (${t.hint})`}
                  title={`${t.label} — ${t.hint}`}
                  tabIndex={selected || (!theme.auto && i === 0 && theme.active !== LIGHT_THEMES.find((l) => l.id === theme.active)?.id) ? 0 : -1}
                  className={selected ? "tp-sw on" : "tp-sw"}
                  onClick={() => onChange(pickPalette(theme, t.id))}
                  onMouseEnter={() => setHovered(t.id)}
                  onMouseLeave={() => setHovered((h) => (h === t.id ? null : h))}
                  onFocus={() => setHovered(t.id)}
                  onBlur={() => setHovered((h) => (h === t.id ? null : h))}
                >
                  <SwatchChip palette={t.id} />
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
