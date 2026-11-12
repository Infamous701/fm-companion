import { useMemo, useState } from "react";
import { groupFields, searchFields, sortedGroups, type MenuField } from "../lib/columnMenu";
import { POSITIONS_BOTTOM_UP } from "../lib/pitch";

/**
 * Pick one field to add as a column: a search box, then the fields that fit it (Enter picks the first), or, with
 * nothing typed, every field by group.
 */
export function ColumnPicker({ fields, names, after, onPick }: {
  fields: MenuField[];
  names: ReadonlyMap<string, string>;
  /** The heading of the column the new one will go to the right of; said above the search box. */
  after?: string;
  onPick: (key: string) => void;
}) {
  const [query, setQuery] = useState("");
  const found = useMemo(() => searchFields(fields, query, names), [fields, query, names]);
  // each group's fields A to Z, except the positions, which go in pitch order (search results keep their own
  // order: best match first)
  const groups = useMemo(() => sortedGroups(groupFields(fields), { Positions: POSITIONS_BOTTOM_UP.map((p) => `pos.${p}`) }), [fields]);
  const searching = query.trim() !== "";

  const row = (f: MenuField, hint: boolean) => (
    <button key={f.key} className="pick-row" role="menuitem" onClick={() => onPick(f.key)}>
      {f.label}
      {f.short && <span className="col-short">{f.short}</span>}
      {hint && <span className="col-group">{f.group}</span>}
    </button>
  );

  return (
    <div className="ctx-picker">
      {after && (
        <p className="ctx-note">
          New column goes to the right of <b>{after}</b>
        </p>
      )}
      <input
        className="col-search"
        type="search"
        placeholder="Search fields…"
        aria-label="Search fields to add"
        autoFocus
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && found[0]) onPick(found[0].key);
        }}
      />
      <div className="pick-list">
        {searching ? (
          found.length > 0 ? (
            found.map((f) => row(f, true))
          ) : (
            <p className="col-none">No field matches “{query.trim()}”.</p>
          )
        ) : groups.length > 0 ? (
          groups.map((g) => (
            <details className="col-group-box" key={g.group}>
              <summary>
                {g.group}
                <span className="col-group">{g.fields.length}</span>
              </summary>
              {g.fields.map((f) => row(f, false))}
            </details>
          ))
        ) : (
          <p className="col-none">Every field is already a column.</p>
        )}
      </div>
    </div>
  );
}
