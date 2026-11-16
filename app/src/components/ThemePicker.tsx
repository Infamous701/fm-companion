import { useEffect, useRef, useState } from "react";
import { stepIndex } from "../lib/listNav";
import { THEMES, THEME_GROUPS, type Theme } from "../lib/theme";
import { CheckIcon, ChevronDownIcon } from "./Icons";

/** A small disc showing a theme's background and accent. It carries its own data-theme, so the colours come from the CSS. */
function Swatch({ id }: { id: Theme }) {
  if (id === "system") {
    return (
      <span className="swatch-split" aria-hidden="true">
        <span className="swatch-half" data-theme="dark" />
        <span className="swatch-half" data-theme="light" />
      </span>
    );
  }
  return <span className="swatch" data-theme={id} aria-hidden="true" />;
}

/** The colour theme: a button that opens a list, grouped, with a swatch beside each name. */
export function ThemePicker({ theme, onChange, showLabel = true }: { theme: Theme; onChange: (t: Theme) => void; showLabel?: boolean }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const options = useRef<(HTMLDivElement | null)[]>([]);
  const current = THEMES.find((t) => t.id === theme) ?? THEMES[1];
  const ordered = THEME_GROUPS.flatMap((g) => THEMES.filter((t) => t.group === g.id));

  // Opening puts the keyboard on the chosen theme.
  useEffect(() => {
    if (!open) return;
    options.current[ordered.findIndex((t) => t.id === theme)]?.focus();
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps

  // A click anywhere else closes the list.
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (root.current && !root.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  const choose = (t: Theme) => {
    onChange(t);
    setOpen(false);
    trigger.current?.focus();
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const at = options.current.findIndex((el) => el === document.activeElement);
    const to = stepIndex(e.key, at < 0 ? 0 : at, ordered.length);
    if (to !== null) {
      e.preventDefault();
      options.current[to]?.focus();
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (at >= 0) choose(ordered[at].id);
    } else if (e.key === "Escape") {
      e.preventDefault();
      setOpen(false);
      trigger.current?.focus();
    } else if (e.key === "Tab") {
      setOpen(false);
    }
  };

  let index = -1;
  return (
    <div className="dd-field">
      {showLabel && <span className="dd-label">Theme</span>}
    <div className="dd" ref={root}>
      <button
        ref={trigger}
        type="button"
        className="dd-trigger"
        aria-label={`Theme: ${current.label}`}
        title="Theme"
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" && !open) {
            e.preventDefault();
            setOpen(true);
          }
        }}
      >
        <Swatch id={current.id} />
        <span className="dd-text">{current.label}</span>
        <ChevronDownIcon />
      </button>

      {open && (
        <div className="dd-menu" role="listbox" aria-label="Theme" onKeyDown={onKeyDown}>
          {THEME_GROUPS.map((g) => (
            <div key={g.id} role="group" aria-label={g.label}>
              <div className="dd-heading" aria-hidden="true">
                {g.label}
              </div>
              {THEMES.filter((t) => t.group === g.id).map((t) => {
                index += 1;
                const i = index;
                return (
                  <div
                    key={t.id}
                    ref={(el) => {
                      options.current[i] = el;
                    }}
                    role="option"
                    tabIndex={-1}
                    aria-selected={t.id === theme}
                    className="dd-option"
                    onClick={() => choose(t.id)}
                  >
                    <Swatch id={t.id} />
                    <span className="dd-text">{t.label}</span>
                    {t.id === theme && <CheckIcon />}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      )}
    </div>
    </div>
  );
}
