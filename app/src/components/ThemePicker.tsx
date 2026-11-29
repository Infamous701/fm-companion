import { useRef } from "react";
import { stepIndex } from "../lib/listNav";
import { THEMES, THEME_GROUPS, type Palette, type Theme } from "../lib/theme";
import { CheckIcon } from "./Icons";

/** Mini window preview carrying its own `data-theme`, so every surface, border and accent comes straight from tokens.css. */
function MiniWindow({ palette }: { palette: Palette }) {
  return (
    <span className="tp-win" data-theme={palette} aria-hidden="true">
      <span className="tp-side" />
      <span className="tp-main">
        <span className="tp-bar" />
        <span className="tp-dot" />
      </span>
    </span>
  );
}

/** Split dark/light mini window for the automatic "System" option. */
function SystemWindow() {
  return (
    <span className="tp-win tp-split" aria-hidden="true">
      <span className="tp-half" data-theme="dark">
        <span className="tp-dot" />
      </span>
      <span className="tp-half" data-theme="light">
        <span className="tp-dot" />
      </span>
    </span>
  );
}

/**
 * Visual theme picker in Settings -> Appearance: an Automatic ("System") toggle beside the heading, followed by
 * symmetric Dark and Light swatch grids that apply immediately so the app updates live behind the modal.
 */
export function ThemePicker({ theme, onChange }: { theme: Theme; onChange: (t: Theme) => void }) {
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const ordered = THEME_GROUPS.flatMap((g) => THEMES.filter((t) => t.group === g.id));
  const systemTheme = THEMES[0];
  const paletteGroups = THEME_GROUPS.filter((g) => g.id !== "system");

  const onKeyDown = (e: React.KeyboardEvent) => {
    const key = e.key === "ArrowRight" ? "ArrowDown" : e.key === "ArrowLeft" ? "ArrowUp" : e.key;
    const at = buttons.current.findIndex((el) => el === document.activeElement);
    const to = stepIndex(key, at < 0 ? 0 : at, ordered.length);
    if (to !== null) {
      e.preventDefault();
      const next = ordered[to];
      if (next) {
        onChange(next.id);
        buttons.current[to]?.focus();
      }
    }
  };

  let index = 0;
  return (
    <div className="tp" role="radiogroup" aria-label="Theme" onKeyDown={onKeyDown}>
      <div className="tp-header">
        <div className="set-text">
          <div className="set-title">Theme</div>
          <div className="set-hint">The colours of the app. “System” follows your device’s light or dark setting.</div>
        </div>
        <button
          ref={(el) => {
            buttons.current[0] = el;
          }}
          type="button"
          role="radio"
          aria-checked={theme === systemTheme.id}
          tabIndex={theme === systemTheme.id ? 0 : -1}
          className={theme === systemTheme.id ? "tp-card tp-system active" : "tp-card tp-system"}
          onClick={() => onChange(systemTheme.id)}
        >
          <SystemWindow />
          <span className="tp-meta">
            <span className="tp-name">
              {systemTheme.label}
              {theme === systemTheme.id && <CheckIcon />}
            </span>
            <span className="tp-hint">{systemTheme.hint}</span>
          </span>
        </button>
      </div>

      {paletteGroups.map((g) => (
        <div key={g.id} className="tp-group" role="group" aria-label={g.label}>
          <div className="tp-group-label" aria-hidden="true">
            {g.label}
          </div>
          <div className="tp-grid">
            {THEMES.filter((t): t is Extract<(typeof THEMES)[number], { id: Palette }> => t.group === g.id).map((t) => {
              index += 1;
              const i = index;
              const active = theme === t.id;
              return (
                <button
                  key={t.id}
                  ref={(el) => {
                    buttons.current[i] = el;
                  }}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  tabIndex={active ? 0 : -1}
                  className={active ? "tp-card active" : "tp-card"}
                  onClick={() => onChange(t.id)}
                >
                  <MiniWindow palette={t.id} />
                  <span className="tp-meta">
                    <span className="tp-name">
                      {t.label}
                      {active && <CheckIcon />}
                    </span>
                    <span className="tp-hint">{t.hint}</span>
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      ))}
    </div>
  );
}
