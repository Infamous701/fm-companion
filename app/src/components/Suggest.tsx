import { useEffect, useState } from "react";
import type { Subject } from "../bindings";
import { api } from "../lib/api";
import { useDebounced } from "../lib/useDebounced";

/** Text fields the backend can suggest values for. */
export const SUGGESTED = new Set(["club", "nation", "nation_code", "division", "best_position", "name"]);

/** Feeds the browser's own list under a text box, from the values the database holds. */
export function Suggestions({ listId, subject, field, text }: { listId: string; subject: Subject; field: string; text: string }) {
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
