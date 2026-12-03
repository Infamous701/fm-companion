import { useEffect, useMemo, useRef, useState } from "react";
import type { Filter } from "../bindings";
import { findFilter, withOnly } from "../lib/sheet";
import { radioGroupKeyDown } from "../lib/tabs";
import { searchTraits, TRAIT_GROUPS, traitLabel, traitPick, TRAITS_FIELD, traitsFilter, withoutTrait, withTrait, type TraitPick } from "../lib/traits";
import { ClearIcon, MinusIcon, PlusIcon } from "./Icons";

type Update = (fn: (filters: Filter[]) => Filter[]) => void;

/**
 * The Traits section of the filter panel: one box to find a trait by name (empty, it lists every trait by group), the
 * picked traits as chips, and an All / Any switch once two or more are wanted. Enter (or a click) wants the trait under
 * the cursor, Shift+Enter (or the row's minus) rules it out, Escape closes the list. On a chip, the minus or plus (or a
 * right-click) turns it between wanted and ruled out, and the cross drops it.
 */
export function TraitPicker({ filters, update }: { filters: Filter[]; update: Update }) {
  const pick = traitPick(findFilter(filters, TRAITS_FIELD, ["in", "contains"]));
  const [text, setText] = useState("");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  const set = (p: TraitPick) => update((all) => withOnly(all, TRAITS_FIELD, traitsFilter(p)));

  const taken = new Set([...pick.want, ...pick.not]);
  const found = useMemo(() => new Set(searchTraits(text)), [text]);
  const groups = TRAIT_GROUPS.map((g) => ({ title: g.title, keys: g.keys.filter((k) => found.has(k) && !taken.has(k)) })).filter((g) => g.keys.length > 0);
  const options = groups.flatMap((g) => g.keys);
  const at = Math.min(active, options.length - 1);

  useEffect(() => {
    if (!open || at < 0) return;
    listRef.current?.querySelectorAll<HTMLElement>('[role="option"]')[at]?.scrollIntoView({ block: "nearest" });
  }, [at, open]);

  const choose = (key: string, out: boolean) => {
    set(withTrait(pick, key, out));
    setText("");
    setActive(0);
  };

  const listId = "trait-options";
  return (
    <div className="trait-picker" data-field={TRAITS_FIELD}>
      <span className="suggest" data-suggest={TRAITS_FIELD}>
        <span className="suggest-field">
          <input
            className="sheet-text"
            aria-label="Find a trait"
            role="combobox"
            aria-autocomplete="list"
            aria-expanded={open}
            aria-controls={open ? listId : undefined}
            aria-activedescendant={open && at >= 0 ? `${listId}-${options[at]}` : undefined}
            autoComplete="off"
            placeholder="Find a trait, e.g. curls"
            title="Enter wants the trait, Shift+Enter rules it out"
            value={text}
            onFocus={() => setOpen(true)}
            onBlur={() => setOpen(false)}
            onChange={(e) => {
              setText(e.target.value);
              setOpen(true);
              setActive(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                setOpen(true);
                if (options.length > 0) setActive((a) => (Math.max(0, Math.min(a, options.length - 1)) + (e.key === "ArrowDown" ? 1 : options.length - 1)) % options.length);
              } else if (e.key === "Enter" && open && at >= 0) {
                e.preventDefault();
                choose(options[at], e.shiftKey);
              } else if (e.key === "Escape" && open) {
                e.preventDefault();
                e.stopPropagation();
                setOpen(false);
              }
            }}
          />
          {text !== "" && (
            <button type="button" className="suggest-clear" aria-label="Clear" title="Clear" onMouseDown={(e) => e.preventDefault()} onClick={() => setText("")}>
              <ClearIcon />
            </button>
          )}
        </span>
        {open && (
          // a press must not take focus from the box (its blur closes the list)
          <div ref={listRef} id={listId} className="suggest-drop trait-drop" role="listbox" aria-label="Traits" onMouseDown={(e) => e.preventDefault()}>
            {options.length === 0 && <div className="suggest-more">{taken.size > 0 && text === "" ? "Every trait is picked" : `No trait called “${text}”`}</div>}
            {groups.map((g) => (
              <div key={g.title} role="group" aria-label={g.title}>
                <div className="trait-group">{g.title}</div>
                {g.keys.map((k) => {
                  const i = options.indexOf(k);
                  return (
                    <div key={k} className={i === at ? "trait-option active" : "trait-option"} onMouseEnter={() => setActive(i)}>
                      <button type="button" id={`${listId}-${k}`} role="option" aria-selected={i === at} className="suggest-item" tabIndex={-1} onClick={() => choose(k, false)}>
                        {traitLabel(k)}
                      </button>
                      <button type="button" className="trait-out" tabIndex={-1} aria-label={`Rule out ${traitLabel(k)}`} title="Rule out (Shift+Enter)" onClick={() => choose(k, true)}>
                        <MinusIcon />
                      </button>
                    </div>
                  );
                })}
              </div>
            ))}
          </div>
        )}
      </span>
      {taken.size > 0 && (
        <div className="trait-chips" role="list" aria-label="Picked traits">
          {[...pick.want.map((k) => [k, false] as const), ...pick.not.map((k) => [k, true] as const)].map(([k, out]) => (
            <span
              key={k}
              role="listitem"
              className={out ? "trait-chip out" : "trait-chip"}
              title={out ? "Ruled out: right-click to want it instead" : "Wanted: right-click to rule it out instead"}
              onContextMenu={(e) => {
                e.preventDefault();
                set(withTrait(pick, k, !out));
              }}
            >
              <span>{out ? `Not ${traitLabel(k)}` : traitLabel(k)}</span>
              <button type="button" aria-label={out ? `Want ${traitLabel(k)}` : `Rule out ${traitLabel(k)}`} title={out ? "Want it instead" : "Rule it out instead"} onClick={() => set(withTrait(pick, k, !out))}>
                {out ? <PlusIcon /> : <MinusIcon />}
              </button>
              <button type="button" aria-label={`Remove ${traitLabel(k)}`} title="Remove" onClick={() => set(withoutTrait(pick, k))}>
                <ClearIcon />
              </button>
            </span>
          ))}
        </div>
      )}
      {pick.want.length > 1 && (
        <div className="sheet-row trait-match">
          <span className="sheet-label">Match</span>
          <span className="seg" role="radiogroup" aria-label="Match traits" onKeyDown={radioGroupKeyDown}>
            {([["all", true], ["any", false]] as const).map(([name, all]) => (
              <button
                key={name}
                type="button"
                role="radio"
                aria-checked={pick.all === all}
                tabIndex={pick.all === all ? 0 : -1}
                className={pick.all === all ? "on" : undefined}
                title={all ? "Players with every trait picked" : "Players with at least one of them"}
                onClick={() => set({ ...pick, all })}
              >
                {all ? "All" : "Any"}
              </button>
            ))}
          </span>
        </div>
      )}
    </div>
  );
}
