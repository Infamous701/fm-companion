import { useEffect, useMemo, useState } from "react";
import type { FieldDef, Subject } from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { isMoneyField, OP_LABELS, opsFor, withField, type FilterRow } from "../lib/filters";
import { useDebounced } from "../lib/useDebounced";

/** Text fields the backend can suggest values for. */
const SUGGESTED = new Set(["club", "nation", "nation_code", "division", "best_position", "name"]);

interface Props {
  subject: Subject;
  defs: FieldDef[];
  rows: FilterRow[];
  errors: Map<number, string>;
  onChange: (rows: FilterRow[]) => void;
  onAdd: () => void;
  onApply: () => void;
  onClear: () => void;
  busy: boolean;
}

/** Stacked filters: every row must hold. Nothing is searched until the user applies them. */
export function FilterBuilder({ subject, defs, rows, errors, onChange, onAdd, onApply, onClear, busy }: Props) {
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);
  const groups = useMemo(() => {
    const m = new Map<string, FieldDef[]>();
    for (const d of defs) m.set(d.group, [...(m.get(d.group) ?? []), d]);
    return [...m];
  }, [defs]);
  const patch = (id: number, p: Partial<FilterRow>) => onChange(rows.map((r) => (r.id === id ? { ...r, ...p } : r)));

  return (
    <section className="card filters" aria-label="Filters">
      <h2>Filters</h2>
      {rows.length === 0 && <p className="muted small">No filters: every player is listed. Add one to narrow the list.</p>}
      {rows.map((r) => {
        const def = byKey.get(r.field);
        if (!def) return null;
        const err = errors.get(r.id);
        return (
          <div className="filter-row" key={r.id}>
            <select
              aria-label="Field"
              value={r.field}
              onChange={(e) => {
                const d = byKey.get(e.target.value);
                if (d) onChange(rows.map((x) => (x.id === r.id ? withField(x, d) : x)));
              }}
            >
              {groups.map(([g, list]) => (
                <optgroup key={g} label={g}>
                  {list.map((d) => (
                    <option key={d.key} value={d.key}>
                      {d.label}
                    </option>
                  ))}
                </optgroup>
              ))}
            </select>
            <select aria-label="Condition" value={r.op} onChange={(e) => patch(r.id, { op: e.target.value as FilterRow["op"] })}>
              {opsFor(def.kind).map((o) => (
                <option key={o} value={o}>
                  {OP_LABELS[o]}
                </option>
              ))}
            </select>
            <ValueInput subject={subject} def={def} value={r.a} onChange={(a) => patch(r.id, { a })} onEnter={onApply} id={`f${r.id}a`} />
            {r.op === "between" && (
              <>
                <span className="muted">and</span>
                <ValueInput subject={subject} def={def} value={r.b} onChange={(b) => patch(r.id, { b })} onEnter={onApply} id={`f${r.id}b`} />
              </>
            )}
            {isMoneyField(def.key) && <MoneyHint />}
            <button className="btn quiet" aria-label={`Remove the ${def.label} filter`} onClick={() => onChange(rows.filter((x) => x.id !== r.id))}>
              Remove
            </button>
            {err && (
              <p className="field-error" role="alert">
                {err}
              </p>
            )}
          </div>
        );
      })}
      <div className="filter-actions">
        <button className="btn" onClick={onAdd}>
          Add a filter
        </button>
        <button className="btn good" onClick={onApply} disabled={busy}>
          Search
        </button>
        <button className="btn quiet" onClick={onClear} disabled={rows.length === 0}>
          Clear all
        </button>
      </div>
    </section>
  );
}

function MoneyHint() {
  const { money } = useApp();
  return <span className="muted small">in {money.currency} (K, M)</span>;
}

function ValueInput({ subject, def, value, onChange, onEnter, id }: {
  subject: Subject;
  def: FieldDef;
  value: string;
  onChange: (v: string) => void;
  onEnter: () => void;
  id: string;
}) {
  if (def.kind === "bool") {
    return (
      <select aria-label="Value" value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="true">yes</option>
        <option value="false">no</option>
      </select>
    );
  }
  const suggest = def.kind === "text" && SUGGESTED.has(def.key);
  return (
    <>
      <input
        id={id}
        aria-label={`${def.label} value`}
        className="filter-value"
        type="text"
        inputMode={def.kind === "number" ? "decimal" : undefined}
        placeholder={def.kind === "date" ? "2030-06-21" : undefined}
        value={value}
        list={suggest ? `${id}-list` : undefined}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && onEnter()}
      />
      {suggest && <Suggestions listId={`${id}-list`} subject={subject} field={def.key} text={value} />}
    </>
  );
}

/** Feeds the browser's own list under a text box, from the values the database holds. */
function Suggestions({ listId, subject, field, text }: { listId: string; subject: Subject; field: string; text: string }) {
  // for "one of" lists, suggest for the part being typed
  const last = useDebounced(text.split(",").pop()?.trim() ?? "", 200);
  const [items, setItems] = useState<string[]>([]);
  useEffect(() => {
    let cancelled = false;
    if (last.length < 2) {
      setItems([]);
      return;
    }
    api
      .suggest(subject, field, last)
      .then((v) => !cancelled && setItems(v))
      .catch(() => !cancelled && setItems([]));
    return () => {
      cancelled = true;
    };
  }, [subject, field, last]);
  return (
    <datalist id={listId}>
      {items.map((i) => (
        <option key={i} value={i} />
      ))}
    </datalist>
  );
}
