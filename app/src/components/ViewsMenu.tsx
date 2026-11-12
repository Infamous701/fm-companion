import { useState } from "react";
import type { Preset } from "../bindings";
import { CheckIcon, TrashIcon } from "./Icons";

/**
 * The saved views, as the contents of a popover: click one to apply it, save the table as it is under a name
 * (the same name replaces that view), delete a view after a second click that asks "Delete?".
 */
export function ViewsMenu({ views, activeId, error, onApply, onSave, onDelete }: {
  views: Preset[];
  /** The view the table is showing exactly, if any. */
  activeId: number | null;
  error: string | null;
  onApply: (view: Preset) => void;
  onSave: (name: string) => Promise<void>;
  onDelete: (id: number) => void;
}) {
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [confirm, setConfirm] = useState<number | null>(null);
  const trimmed = name.trim();
  const replaces = views.some((v) => v.name === trimmed);

  const save = async () => {
    if (!trimmed || saving) return;
    setSaving(true);
    try {
      await onSave(trimmed);
      setName("");
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <h3>Views</h3>
      {views.length === 0 ? (
        <p className="col-none">No saved views yet. A view keeps the filters, the sort and the columns together.</p>
      ) : (
        <ul className="view-list">
          {views.map((v) => (
            <li key={v.id} className={v.id === activeId ? "view-row on" : "view-row"}>
              {confirm === v.id ? (
                <>
                  <span className="view-ask">Delete “{v.name}”?</span>
                  <button className="btn quiet view-delete" onClick={() => { onDelete(v.id); setConfirm(null); }}>
                    Delete
                  </button>
                  <button className="btn quiet" autoFocus onClick={() => setConfirm(null)}>
                    Keep
                  </button>
                </>
              ) : (
                <>
                  <button className="view-name" title="Apply this view" onClick={() => onApply(v)}>
                    <span className="view-check">{v.id === activeId && <CheckIcon />}</span>
                    {v.name}
                    <span className="col-group">
                      {v.def.filters.length} {v.def.filters.length === 1 ? "filter" : "filters"}
                      {(v.def.columns ?? []).length > 0 && `, ${(v.def.columns ?? []).length} columns`}
                    </span>
                  </button>
                  <button className="view-x" aria-label={`Delete the view ${v.name}`} title="Delete this view" onClick={() => setConfirm(v.id)}>
                    <TrashIcon />
                  </button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      <h4 className="col-section">Save the table as it is</h4>
      <form
        className="view-save"
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <input
          className="col-search"
          placeholder="Name this view…"
          aria-label="Name of the view"
          maxLength={60}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button className="btn" type="submit" disabled={!trimmed || saving} title={replaces ? "A view with this name exists: replace it" : "Save the filters, sort and columns"}>
          {replaces ? "Replace" : "Save"}
        </button>
      </form>
      {error && <p className="field-error" role="alert">{error}</p>}
    </>
  );
}
