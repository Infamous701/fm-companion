import { useEffect, useRef, useState } from "react";
import type { Subject, Suggested } from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { useDebounced } from "../lib/useDebounced";

const NONE: Suggested = { values: [], total: 0 };

/** Text fields the backend can suggest values for. */
export const SUGGESTED = new Set(["club", "loan_from", "nation", "nation_code", "division", "best_position", "name"]);

/**
 * Values from the database that start like the part of `text` being typed (after the last comma, for
 * "one of" lists). Nothing until two characters are typed; a stale answer is ignored.
 */
export function useSuggestions(subject: Subject, field: string, text: string, enabled: boolean): Suggested {
  const { dataVersion } = useApp();
  const last = useDebounced(text.split(",").pop()?.trim() ?? "", 200);
  const [found, setFound] = useState<Suggested>(NONE);
  useEffect(() => {
    let cancelled = false;
    if (!enabled || last.length < 2) {
      setFound(NONE);
      return;
    }
    api
      .suggest(subject, field, last)
      .then((v) => !cancelled && setFound(v))
      .catch(() => !cancelled && setFound(NONE));
    return () => {
      cancelled = true;
    };
  }, [subject, field, last, enabled, dataVersion]);
  return found;
}

/** `text` with the part being typed (after the last comma) replaced by `value`. */
export function withPicked(text: string, value: string): string {
  const parts = text.split(",");
  parts[parts.length - 1] = value;
  return parts.map((p) => p.trim()).join(", ");
}

/** The suggestions under a text box, drawn in the app's own style (the browser's list cannot be styled). */
export function SuggestList({ id, items, total, active, onActive, onPick }: {
  id?: string;
  items: string[];
  /** How many values matched in all; more than `items` when the list was cut short. */
  total: number;
  active: number;
  onActive: (i: number) => void;
  onPick: (value: string) => void;
}) {
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (active < 0) return;
    listRef.current?.querySelectorAll<HTMLElement>('[role="option"]')[active]?.scrollIntoView({ block: "nearest" });
  }, [active]);

  return (
    // a press must not take focus from the box, or its blur would apply the half-typed text first
    <div ref={listRef} id={id} className="suggest-drop" role="listbox" onMouseDown={(e) => e.preventDefault()}>
      {items.map((v, i) => (
        <button
          key={v}
          type="button"
          id={id ? `${id}-opt-${i}` : undefined}
          role="option"
          aria-selected={i === active}
          title={v}
          className={i === active ? "suggest-item active" : "suggest-item"}
          onMouseEnter={() => onActive(i)}
          onClick={() => onPick(v)}
        >
          {v}
        </button>
      ))}
      {total > items.length && <div className="suggest-more">and {total - items.length} more: keep typing</div>}
    </div>
  );
}
