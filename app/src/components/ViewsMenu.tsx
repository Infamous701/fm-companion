import { useState } from "react";
import type { Preset } from "../bindings";
import type { useSavedViews } from "../lib/useSavedViews";
import { CheckIcon, TrashIcon, ViewsIcon } from "./Icons";
import { Popover } from "./Popover";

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
          {views.map((v, idx) => (
            <li key={v.id} className={v.id === activeId ? "view-row on" : "view-row"}>
              {confirm === v.id ? (
                <>
                  <span className="view-ask">Delete “{v.name}”?</span>
                  <button type="button" className="btn quiet view-delete" onClick={() => { onDelete(v.id); setConfirm(null); }}>
                    Delete
                  </button>
                  <button type="button" className="btn quiet" autoFocus onClick={() => setConfirm(null)}>
                    Keep
                  </button>
                </>
              ) : (
                <>
                  <button type="button" className="view-name" autoFocus={idx === 0} title="Apply this view" onClick={() => onApply(v)}>
                    <span className="view-check">{v.id === activeId && <CheckIcon />}</span>
                    {v.name}
                    <span className="col-group">
                      {v.def.filters.length} {v.def.filters.length === 1 ? "filter" : "filters"}
                      {(v.def.columns ?? []).length > 0 && `, ${(v.def.columns ?? []).length} columns`}
                    </span>
                  </button>
                  <button type="button" className="view-x" aria-label={`Delete the view ${v.name}`} title="Delete this view" onClick={() => setConfirm(v.id)}>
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
          autoFocus={views.length === 0}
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

/** The Views button of a list table and its menu (`views` from `useSavedViews`). */
export function ViewsButton({ views }: { views: ReturnType<typeof useSavedViews> }) {
  return (
    <span className="anchor">
      <button type="button" className="btn quiet" onClick={() => views.setOpen((o) => !o)} aria-expanded={views.open}>
        <ViewsIcon /> Views
      </button>
      {views.open && (
        <Popover align="right" label="Views" onClose={() => views.setOpen(false)}>
          <ViewsMenu
            views={views.views}
            activeId={views.activeId}
            error={views.error}
            onApply={views.applyView}
            onSave={views.save}
            onDelete={views.remove}
          />
        </Popover>
      )}
    </span>
  );
}
