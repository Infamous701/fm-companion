import { useEffect, useMemo, useRef, useState } from "react";
import type { FieldDef, Filter, Subject } from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import {
  describeFilter,
  fieldLabel,
  isMoneyField,
  newRow,
  OP_LABELS,
  opsFor,
  rowFromFilter,
  toFilter,
  withField,
  type FilterRow,
} from "../lib/filters";
import { useDebounced } from "../lib/useDebounced";
import { CloseIcon, PlusIcon } from "./Icons";
import { Popover } from "./Popover";

/** Text fields the backend can suggest values for. */
const SUGGESTED = new Set(["club", "nation", "nation_code", "division", "best_position", "name"]);

interface Props {
  subject: Subject;
  defs: FieldDef[];
  filters: Filter[];
  onChange: (filters: Filter[]) => void;
}

type Editing = { kind: "none" } | { kind: "pick" } | { kind: "edit"; index: number | null; row: FilterRow };

/**
 * The filters as chips, each one click away from editing or removing, and a button that opens a
 * searchable field picker. Every change applies at once: a chip only ever holds a valid filter.
 */
export function FilterChips({ subject, defs, filters, onChange }: Props) {
  const { money } = useApp();
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);
  const [editing, setEditing] = useState<Editing>({ kind: "none" });
  const nextId = useRef(1);
  const close = () => setEditing({ kind: "none" });

  return (
    <div className="fchips" aria-label="Filters">
      {filters.map((f, i) => {
        const def = byKey.get(f.field);
        if (!def) return null;
        const isEditing = editing.kind === "edit" && editing.index === i;
        return (
          <span className="anchor" key={`${i}-${f.field}-${f.op}-${JSON.stringify(f.value)}`}>
            <span className="fchip">
              <button
                className="fchip-label"
                title="Edit this filter"
                onClick={() => setEditing({ kind: "edit", index: i, row: rowFromFilter(nextId.current++, f, def, money) })}
              >
                {describeFilter(f, def, money)}
              </button>
              <button className="fchip-x" aria-label={`Remove: ${describeFilter(f, def, money)}`} onClick={() => onChange(filters.filter((_, j) => j !== i))}>
                <CloseIcon />
              </button>
            </span>
            {isEditing && (
              <Popover onClose={close} label="Edit filter">
                <Editor
                  subject={subject}
                  def={def}
                  initial={editing.row}
                  submitLabel="Update"
                  onSubmit={(nf) => {
                    onChange(filters.map((x, j) => (j === i ? nf : x)));
                    close();
                  }}
                  onCancel={close}
                />
              </Popover>
            )}
          </span>
        );
      })}

      <span className="anchor">
        <button className="btn" onClick={() => setEditing(editing.kind === "pick" ? { kind: "none" } : { kind: "pick" })}>
          <PlusIcon /> Add filter
        </button>
        {editing.kind === "pick" && (
          <Popover onClose={close} label="Add a filter">
            <FieldPicker defs={defs} onPick={(d) => setEditing({ kind: "edit", index: null, row: newRow(nextId.current++, d) })} />
          </Popover>
        )}
        {editing.kind === "edit" && editing.index === null && (
          <Popover onClose={close} label="New filter">
            <Editor
              key={editing.row.field}
              subject={subject}
              def={byKey.get(editing.row.field) ?? defs[0]}
              initial={editing.row}
              submitLabel="Add"
              onChangeField={(d) => setEditing({ kind: "edit", index: null, row: withField(editing.row, d) })}
              defs={defs}
              onSubmit={(nf) => {
                onChange([...filters, nf]);
                close();
              }}
              onCancel={close}
            />
          </Popover>
        )}
      </span>
      {filters.length > 0 && (
        <button className="btn quiet" onClick={() => onChange([])}>
          Clear all
        </button>
      )}
    </div>
  );
}

/** Step one: find a field. Typing narrows the list, Enter takes the first match. */
function FieldPicker({ defs, onPick }: { defs: FieldDef[]; onPick: (d: FieldDef) => void }) {
  const [text, setText] = useState("");
  const shown = useMemo(() => {
    const t = text.trim().toLowerCase();
    return defs.filter((d) => t === "" || d.label.toLowerCase().includes(t) || d.key.toLowerCase().includes(t));
  }, [defs, text]);
  const groups = useMemo(() => {
    const m = new Map<string, FieldDef[]>();
    for (const d of shown) m.set(d.group, [...(m.get(d.group) ?? []), d]);
    return [...m];
  }, [shown]);

  return (
    <>
      <h3>Filter by</h3>
      <input
        type="search"
        autoFocus
        placeholder="Search fields: pace, club, value…"
        aria-label="Search fields"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && shown[0] && onPick(shown[0])}
      />
      <div className="field-list">
        {groups.map(([g, list]) => (
          <div key={g}>
            <div className="field-group">{g}</div>
            {list.map((d) => (
              <button key={d.key} className="field-option" onClick={() => onPick(d)}>
                {fieldLabel(d.label)}
              </button>
            ))}
          </div>
        ))}
        {shown.length === 0 && <p className="muted small">No field matches “{text}”.</p>}
      </div>
    </>
  );
}

/** Step two: the condition and the value. */
function Editor({ subject, def, defs, initial, submitLabel, onChangeField, onSubmit, onCancel }: {
  subject: Subject;
  def: FieldDef;
  defs?: FieldDef[];
  initial: FilterRow;
  submitLabel: string;
  onChangeField?: (d: FieldDef) => void;
  onSubmit: (f: Filter) => void;
  onCancel: () => void;
}) {
  const { money } = useApp();
  const [row, setRow] = useState<FilterRow>(initial);
  const [error, setError] = useState<string | null>(null);
  const patch = (p: Partial<FilterRow>) => {
    setRow((r) => ({ ...r, ...p }));
    setError(null);
  };
  const submit = () => {
    const r = toFilter(row, def, money);
    if (r.ok) onSubmit(r.filter);
    else setError(r.why);
  };

  return (
    <div className="editor">
      <h3>{fieldLabel(def.label)}</h3>
      {defs && onChangeField && (
        <select aria-label="Field" value={def.key} onChange={(e) => { const d = defs.find((x) => x.key === e.target.value); if (d) onChangeField(d); }}>
          {defs.map((d) => (
            <option key={d.key} value={d.key}>
              {fieldLabel(d.label)}
            </option>
          ))}
        </select>
      )}
      <div className="line">
        <select aria-label="Condition" value={row.op} onChange={(e) => patch({ op: e.target.value as FilterRow["op"] })}>
          {opsFor(def.kind).map((o) => (
            <option key={o} value={o}>
              {OP_LABELS[o]}
            </option>
          ))}
        </select>
        <ValueInput subject={subject} def={def} value={row.a} onChange={(a) => patch({ a })} onEnter={submit} autoFocus />
        {row.op === "between" && (
          <>
            <span className="muted">and</span>
            <ValueInput subject={subject} def={def} value={row.b} onChange={(b) => patch({ b })} onEnter={submit} />
          </>
        )}
      </div>
      {isMoneyField(def.key) && <p className="muted small">Amounts are in {money.currency}; K and M work, e.g. 500K or 5M.</p>}
      {def.kind === "date" && <p className="muted small">Dates look like 2030-06-21.</p>}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="actions">
        <button className="btn quiet" onClick={onCancel}>
          Cancel
        </button>
        <button className="btn primary" onClick={submit}>
          {submitLabel}
        </button>
      </div>
    </div>
  );
}

function ValueInput({ subject, def, value, onChange, onEnter, autoFocus }: {
  subject: Subject;
  def: FieldDef;
  value: string;
  onChange: (v: string) => void;
  onEnter: () => void;
  autoFocus?: boolean;
}) {
  const listId = useRef(`sugg-${Math.random().toString(36).slice(2)}`).current;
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
        aria-label={`${def.label} value`}
        className="filter-value"
        type="text"
        autoFocus={autoFocus}
        inputMode={def.kind === "number" ? "decimal" : undefined}
        placeholder={def.kind === "date" ? "2030-06-21" : undefined}
        value={value}
        list={suggest ? listId : undefined}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && onEnter()}
      />
      {suggest && <Suggestions listId={listId} subject={subject} field={def.key} text={value} />}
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
