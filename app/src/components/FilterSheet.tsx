import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { FieldDef, Filter, Subject } from "../bindings";
import { useApp } from "../lib/context";
import { CURRENCIES } from "../lib/money";
import { fieldLabel, isMoneyField, parseValue } from "../lib/filters";
import { attributeLabel, PLAYER_GROUPS } from "../lib/groups";
import { filterToToggles, LISTING_FIELD, TOGGLE_LABEL, togglesToFilter, type Toggle } from "../lib/listing";
import { attributeSections, boundValue, boxText, findFilter, selectableFields, withBound, withOnly, type Bound } from "../lib/sheet";
import { PositionPitch } from "./PositionPitch";
import { SUGGESTED, Suggestions } from "./Suggest";

type Update = (fn: (filters: Filter[]) => Filter[]) => void;

/** How long typing must pause before a box is applied. */
const APPLY_AFTER_MS = 350;

/** Fields placed by hand, by section; everything else in the catalogue goes under "More". */
const LAYOUT: { title: string; keys: string[] }[] = [
  { title: "Player", keys: ["name", "age", "nation", "female", "height"] },
  { title: "Ability", keys: ["ca", "pa", "best_position", "current_reputation", "world_reputation", "home_reputation"] },
  { title: "Contract", keys: ["club", "division", "has_contract", "value", "wage", "expires", "release_clause"] },
  { title: "Availability", keys: ["listing", "listed_by_request", "not_for_sale"] },
];

/** Positions in the order the game lists them (the position ratings section). */
const POSITION_ORDER = ["GK", "DL", "DC", "DR", "WBL", "DM", "WBR", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST"];

/** Fields the "Listed for" toggles stand in for: not shown as rows of their own. */
const COVERED = new Set(["transfer_listed", "listed_for_loan"]);

/** Names the sheet shows instead of the catalogue's: the acronyms scouts search by. */
const SHEET_NAMES: Record<string, string> = { ca: "Current ability (CA)", pa: "Potential ability (PA)" };

/**
 * Every filterable field at once, each with its boxes. Typing applies the box after a short pause;
 * Tab moves on to the next box, so many filters are set without leaving the keyboard. A "jump to"
 * box narrows the sheet to matching fields.
 */
export function FilterSheet({ subject, defs, filters, update, focusField, focusToken, onClose }: {
  subject: Subject;
  defs: FieldDef[];
  filters: Filter[];
  update: Update;
  /** Shows and focuses this field (from a chip click). */
  focusField: string | null;
  /** Changes every time a field is asked for, so asking for the same field again refocuses it. */
  focusToken?: unknown;
  onClose: () => void;
}) {
  const { money } = useApp();
  const [find, setFind] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const all = defs;
  defs = useMemo(() => selectableFields(all), [all]);
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);

  // sections: the hand-placed ones, the attribute groups, positions, personality, then the rest
  const sections = useMemo(() => {
    const placed = new Set<string>();
    const pick = (keys: string[]) =>
      keys.map((k) => byKey.get(k)).filter((d): d is FieldDef => {
        if (!d) return false;
        placed.add(d.key);
        return true;
      });
    const out: { title: string; defs: FieldDef[] }[] = LAYOUT.map((s) => ({ title: s.title, defs: pick(s.keys) }));
    for (const g of attributeSections(PLAYER_GROUPS)) out.push({ title: g.title, defs: pick(g.keys.map((k) => `attr.${k}`)) });
    out.push({ title: "Position ratings", defs: pick(POSITION_ORDER.map((p) => `pos.${p}`)) });
    out.push({ title: "Personality (hidden)", defs: defs.filter((d) => d.group === "Personality" && pick([d.key]).length) });
    out.push({ title: "More", defs: defs.filter((d) => !placed.has(d.key) && !COVERED.has(d.key)) });
    return out.filter((s) => s.defs.length > 0);
  }, [defs, byKey]);

  const matches = (d: FieldDef) => {
    const t = find.trim().toLowerCase();
    return t === "" || label(d).toLowerCase().includes(t) || d.key.toLowerCase().includes(t);
  };

  useEffect(() => {
    if (!focusField) return;
    setFind("");
    // after the sheet has rendered the field
    requestAnimationFrame(() => {
      const el = root.current?.querySelector<HTMLElement>(`[data-field="${CSS.escape(focusField)}"] input, [data-field="${CSS.escape(focusField)}"] select, [data-field="${CSS.escape(focusField)}"] button`);
      el?.scrollIntoView({ block: "center" });
      el?.focus();
    });
  }, [focusField, focusToken]);

  const active = (key: string) => filters.some((f) => f.field === key);

  return (
    <section className="sheet" ref={root} aria-label="Filter sheet">
      <div className="sheet-head">
        <h2>Filter sheet</h2>
        <input
          type="search"
          className="sheet-find"
          placeholder="Jump to a field…"
          aria-label="Jump to a field"
          value={find}
          onChange={(e) => setFind(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              const first = root.current?.querySelector<HTMLElement>(".sheet-row input:not([type=search]), .sheet-row select");
              first?.focus();
            }
          }}
        />
        <span className="muted small">Type a value and it applies. Tab moves to the next box.</span>
        <span className="spacer" />
        <button className="btn quiet" onClick={onClose}>
          Done
        </button>
      </div>
      <div className="sheet-grid">
        {sections.map((s) => {
          const shown = s.defs.filter(matches);
          if (shown.length === 0) return null;
          return (
            <fieldset className="sheet-section" key={s.title}>
              <legend>{s.title}</legend>
              {shown.map((d) => (
                <div className={active(d.key) ? "sheet-row on" : "sheet-row"} key={d.key} data-field={d.key}>
                  <span className="sheet-label" title={d.label}>
                    {label(d)}
                    {isMoneyField(d.key) && <span className="muted"> ({CURRENCIES[money.currency].symbol}, K/M)</span>}
                  </span>
                  <FieldBoxes subject={subject} def={d} filters={filters} update={update} />
                </div>
              ))}
            </fieldset>
          );
        })}
      </div>
    </section>
  );
}

/** The name shown in the sheet: FM's attribute names, otherwise the catalogue's label. */
function label(d: FieldDef): string {
  if (SHEET_NAMES[d.key]) return SHEET_NAMES[d.key];
  if (d.key.startsWith("attr.")) return attributeLabel(d.key.slice(5));
  return fieldLabel(d.label);
}

function FieldBoxes({ subject, def, filters, update }: { subject: Subject; def: FieldDef; filters: Filter[]; update: Update }): ReactNode {
  if (def.key === "best_position") return <PositionPicker def={def} filters={filters} update={update} />;
  if (def.key === LISTING_FIELD) return <ListingToggles filters={filters} update={update} />;
  switch (def.kind) {
    case "number":
    case "date":
      return (
        <span className="sheet-boxes">
          <BoundBox def={def} bound="min" filters={filters} update={update} />
          <span className="muted">–</span>
          <BoundBox def={def} bound="max" filters={filters} update={update} />
        </span>
      );
    case "bool":
      return def.key === "female" ? <Gender def={def} filters={filters} update={update} /> : <YesNo def={def} filters={filters} update={update} />;
    case "text":
      return <TextBox subject={subject} def={def} filters={filters} update={update} />;
  }
}

/** Runs `fn` once typing has paused; `now` runs it at once (Enter, leaving the box). */
function useDelayed() {
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  return {
    later: (fn: () => void) => {
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(fn, APPLY_AFTER_MS);
    },
    now: (fn: () => void) => {
      window.clearTimeout(timer.current);
      fn();
    },
  };
}

function BoundBox({ def, bound, filters, update }: { def: FieldDef; bound: Bound; filters: Filter[]; update: Update }) {
  const { money } = useApp();
  // what the user is typing; `null` shows the applied value
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const delay = useDelayed();
  const shown = draft ?? boxText(def, boundValue(filters, def.key, bound), money);

  /** Applies the text; `false` if it is not a valid value (the box then stays as typed). */
  const apply = (text: string): boolean => {
    if (text.trim() === "") {
      setError(null);
      update((f) => withBound(f, def.key, bound, null));
      return true;
    }
    const r = parseValue(def, text, money);
    if ("err" in r) {
      setError(r.err);
      return false;
    }
    setError(null);
    update((f) => withBound(f, def.key, bound, r.v));
    return true;
  };

  return (
    <input
      className={def.kind === "date" ? "sheet-box date" : "sheet-box"}
      aria-label={`${label(def)} ${bound === "min" ? "at least" : "at most"}`}
      aria-invalid={error !== null}
      title={error ?? undefined}
      placeholder={def.kind === "date" ? "yyyy-mm-dd" : bound}
      inputMode={def.kind === "number" && !isMoneyField(def.key) ? "decimal" : undefined}
      value={shown}
      onChange={(e) => {
        const t = e.target.value;
        setDraft(t);
        delay.later(() => apply(t));
      }}
      onKeyDown={(e) => e.key === "Enter" && delay.now(() => apply(shown))}
      onBlur={() => {
        if (draft === null) return;
        let ok = false;
        delay.now(() => {
          ok = apply(draft);
        });
        if (ok) setDraft(null);
      }}
    />
  );
}

function TextBox({ subject, def, filters, update }: { subject: Subject; def: FieldDef; filters: Filter[]; update: Update }) {
  const [draft, setDraft] = useState<string | null>(null);
  const delay = useDelayed();
  const listId = `sheet-${def.key}`;
  const current = findFilter(filters, def.key, ["contains", "eq", "in"]);
  const applied = current ? (Array.isArray(current.value) ? current.value.join(", ") : String(current.value)) : "";
  const shown = draft ?? applied;
  // a nation is picked from a list, so it must match exactly; club and division match part of the name
  const exact = def.key === "nation" || def.key === "nation_code";

  const apply = (text: string) => {
    const parts = text.split(",").map((t) => t.trim()).filter(Boolean);
    const f: Filter | null =
      parts.length === 0
        ? null
        : parts.length > 1
          ? { field: def.key, op: "in", value: parts }
          : { field: def.key, op: exact ? "eq" : "contains", value: parts[0] };
    update((list) => withOnly(list, def.key, f));
  };

  return (
    <>
      <input
        className="sheet-text"
        aria-label={label(def)}
        placeholder={exact ? "exact name" : "part of the name"}
        value={shown}
        list={SUGGESTED.has(def.key) ? listId : undefined}
        onChange={(e) => {
          const t = e.target.value;
          setDraft(t);
          delay.later(() => apply(t));
        }}
        onKeyDown={(e) => e.key === "Enter" && delay.now(() => apply(shown))}
        onBlur={() => {
          if (draft !== null) delay.now(() => apply(draft));
          setDraft(null);
        }}
      />
      {SUGGESTED.has(def.key) && <Suggestions listId={listId} subject={subject} field={def.key} text={shown} />}
    </>
  );
}

function YesNo({ def, filters, update }: { def: FieldDef; filters: Filter[]; update: Update }) {
  const f = findFilter(filters, def.key, ["eq"]);
  const value = f === undefined ? "any" : f.value === true ? "yes" : "no";
  return (
    <span className="seg" role="radiogroup" aria-label={label(def)}>
      {(["any", "yes", "no"] as const).map((v) => (
        <button
          key={v}
          role="radio"
          aria-checked={value === v}
          className={value === v ? "on" : undefined}
          onClick={() => update((list) => withOnly(list, def.key, v === "any" ? null : { field: def.key, op: "eq", value: v === "yes" }))}
        >
          {v}
        </button>
      ))}
    </span>
  );
}

/** "Listed for": Transfer, Loan and Not listed as toggles that combine. None picked means any player. */
function ListingToggles({ filters, update }: { filters: Filter[]; update: Update }) {
  const picked = filterToToggles(findFilter(filters, LISTING_FIELD, ["in", "eq"]));
  const toggle = (t: Toggle) => {
    const next = new Set(picked);
    if (next.has(t)) next.delete(t);
    else next.add(t);
    update((all) => withOnly(all, LISTING_FIELD, togglesToFilter(next)));
  };
  return (
    <span className="toggles" role="group" aria-label="Listed for">
      {(["transfer", "loan", "none"] as const).map((t) => (
        <button key={t} className="qf" aria-pressed={picked.has(t)} onClick={() => toggle(t)}>
          {TOGGLE_LABEL[t]}
        </button>
      ))}
    </span>
  );
}

/** Gender as Both / Male / Female (stored as the yes/no field "female"). */
function Gender({ def, filters, update }: { def: FieldDef; filters: Filter[]; update: Update }) {
  const f = findFilter(filters, def.key, ["eq"]);
  const value = f === undefined ? "both" : f.value === true ? "female" : "male";
  return (
    <span className="seg" role="radiogroup" aria-label="Gender">
      {(["both", "male", "female"] as const).map((v) => (
        <button
          key={v}
          role="radio"
          aria-checked={value === v}
          className={value === v ? "on" : undefined}
          onClick={() => update((list) => withOnly(list, def.key, v === "both" ? null : { field: def.key, op: "eq", value: v === "female" }))}
        >
          {v}
        </button>
      ))}
    </span>
  );
}

/** Best position on a pitch: one picked means "is", several mean "is one of". */
function PositionPicker({ def, filters, update }: { def: FieldDef; filters: Filter[]; update: Update }) {
  const f = findFilter(filters, def.key, ["eq", "in"]);
  const picked = new Set(f ? (Array.isArray(f.value) ? f.value.map(String) : [String(f.value)]) : []);
  const set = (positions: string[]) => {
    const list = POSITION_ORDER.filter((x) => positions.includes(x));
    update((all) =>
      withOnly(all, def.key, list.length === 0 ? null : list.length === 1 ? { field: def.key, op: "eq", value: list[0] } : { field: def.key, op: "in", value: list }),
    );
  };
  return (
    <PositionPitch
      picked={picked}
      onToggle={(p) => set(picked.has(p) ? [...picked].filter((x) => x !== p) : [...picked, p])}
      onSetMany={set}
    />
  );
}
