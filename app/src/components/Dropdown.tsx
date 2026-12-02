import { Fragment, useEffect, useId, useRef, useState, type CSSProperties } from "react";
import { stepIndex } from "../lib/listNav";
import { CheckIcon, ChevronDownIcon } from "./Icons";

export interface DropdownOption<T extends string> {
  value: T;
  label: string;
  /** Optional group header shown above the first option in each contiguous group. */
  group?: string;
}

/**
 * A labelled choice from a short list, in the app's own look (the browser's `<select>` draws its open list
 * itself, so it cannot be themed). The list is exactly as wide as the field. Keys: Arrow Down opens it,
 * the arrows, Home and End move, Enter or Space chooses, Escape closes.
 */
export function Dropdown<T extends string>({ label, value, options, onChange, width, showLabel = true }: {
  label: string;
  value: T;
  options: DropdownOption<T>[];
  onChange: (value: T) => void;
  /** The field's width (a CSS length), wide enough for the longest option. */
  width: string;
  /** Draw the label beside the field; off where the field already sits in a labelled row (it is still read out). */
  showLabel?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const items = useRef<(HTMLDivElement | null)[]>([]);
  const current = options.find((o) => o.value === value) ?? options[0];
  const currentLabel = current?.label ?? "";

  // Opening puts the keyboard on the chosen option.
  useEffect(() => {
    if (!open) return;
    items.current[Math.max(0, options.findIndex((o) => o.value === value))]?.focus();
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

  const choose = (v: T) => {
    onChange(v);
    setOpen(false);
    trigger.current?.focus();
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const at = items.current.findIndex((el) => el === document.activeElement);
    const to = stepIndex(e.key, at < 0 ? 0 : at, options.length);
    if (to !== null) {
      e.preventDefault();
      items.current[to]?.focus();
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (at >= 0) choose(options[at].value);
    } else if (e.key === "Escape") {
      e.preventDefault();
      setOpen(false);
      trigger.current?.focus();
    } else if (e.key === "Tab") {
      setOpen(false);
    }
  };

  const listId = useId();
  return (
    <div className="dd-field">
      {showLabel && <span className="dd-label">{label}</span>}
      <div className="dd" ref={root} style={{ "--dd-w": width } as CSSProperties}>
        <button
          ref={trigger}
          type="button"
          className="dd-trigger"
          disabled={options.length === 0}
          aria-label={label}
          title={label}
          aria-haspopup="listbox"
          aria-expanded={open}
          aria-controls={open ? listId : undefined}
          onClick={() => options.length > 0 && setOpen((o) => !o)}
          onKeyDown={(e) => {
            if ((e.key === "ArrowDown" || e.key === "ArrowUp") && !open && options.length > 0) {
              e.preventDefault();
              setOpen(true);
            } else if (e.key === "Escape" && open) {
              e.preventDefault();
              e.stopPropagation();
              setOpen(false);
            }
          }}
        >
          <span className="dd-text">{currentLabel}</span>
          <ChevronDownIcon />
        </button>

        {open && (
          <div id={listId} className="dd-menu" role="listbox" aria-label={label} onKeyDown={onKeyDown}>
            {options.map((o, i) => {
              const showGroup = o.group && (i === 0 || options[i - 1].group !== o.group);
              return (
                <Fragment key={o.value}>
                  {showGroup && (
                    <div className="dd-group" role="presentation">
                      {o.group}
                    </div>
                  )}
                  <div
                    ref={(el) => {
                      items.current[i] = el;
                    }}
                    role="option"
                    tabIndex={-1}
                    aria-selected={o.value === value}
                    className={o.group ? "dd-option grouped" : "dd-option"}
                    onClick={() => choose(o.value)}
                  >
                    <span className="dd-text">{o.label}</span>
                    {o.value === value && <CheckIcon />}
                  </div>
                </Fragment>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
