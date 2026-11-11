import { useMemo, useRef, useState } from "react";
import type { FieldDef, Filter } from "../bindings";
import { mergeFilters, parseCommand, suggestFields, tokenize } from "../lib/command";
import { useApp } from "../lib/context";
import { chipsFor, fieldLabel } from "../lib/filters";

/**
 * Filters typed on one line. As you type, it shows what each term will become; Enter adds them all.
 * Tab completes the field being typed.
 */
export function CommandBar({ defs, filters, onChange }: {
  defs: FieldDef[];
  filters: Filter[];
  onChange: (filters: Filter[]) => void;
}) {
  const { money } = useApp();
  const [text, setText] = useState("");
  const [tried, setTried] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);
  const parsed = useMemo(() => (text.trim() === "" ? null : parseCommand(text, defs, money)), [text, defs, money]);

  // the word being typed, if it looks like the start of a field name
  const words = tokenize(text);
  const lastWord = /\s$/.test(text) ? "" : words[words.length - 1] ?? "";
  const fieldPart = /^[a-z_]+$/i.test(lastWord) && !/^\d/.test(lastWord) ? lastWord : "";
  const suggestions = fieldPart.length >= 2 ? suggestFields(fieldPart, defs, 6) : [];

  const complete = (d: FieldDef) => {
    const key = d.key.replace(/^(attr|pos|personality)\./, "");
    setText(text.slice(0, text.length - fieldPart.length) + key.toLowerCase() + " ");
    input.current?.focus();
  };

  const submit = () => {
    if (!parsed) return;
    setTried(true);
    if (parsed.errors.length > 0 || parsed.filters.length === 0) return;
    onChange(mergeFilters(filters, parsed.filters));
    setText("");
    setTried(false);
  };

  const preview = parsed ? chipsFor(parsed.filters, byKey, money) : [];

  return (
    <div className="cmd">
      <div className="cmd-box">
        <span className="cmd-prompt" aria-hidden="true">
          ›
        </span>
        <input
          ref={input}
          className="cmd-input"
          aria-label="Type filters"
          placeholder="Type filters: pa 150- age -21 fin 15 otb 15 pace 15 club arsenal pos st,aml"
          value={text}
          spellCheck={false}
          autoComplete="off"
          onChange={(e) => {
            setText(e.target.value);
            setTried(false);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") submit();
            else if (e.key === "Escape") setText("");
            else if (e.key === "Tab" && suggestions.length > 0 && !e.shiftKey) {
              e.preventDefault();
              complete(suggestions[0]);
            }
          }}
        />
        <button className="btn primary" onClick={submit} disabled={!parsed || parsed.filters.length === 0}>
          Add
        </button>
      </div>
      {(suggestions.length > 0 || preview.length > 0 || (parsed && parsed.errors.length > 0)) && (
        <div className="cmd-help">
          {suggestions.length > 0 && (
            <div className="cmd-suggest" aria-label="Fields">
              <span className="muted small">Tab:</span>
              {suggestions.map((d) => (
                <button key={d.key} className="cmd-field" onClick={() => complete(d)}>
                  {fieldLabel(d.label)}
                  <span className="muted"> · {d.key.replace(/^(attr|pos|personality)\./, "").toLowerCase()}</span>
                </button>
              ))}
            </div>
          )}
          {preview.length > 0 && (
            <div className="cmd-preview">
              <span className="muted small">Enter adds:</span>
              {preview.map((c) => (
                <span key={c.key} className="cmd-chip">
                  {c.text}
                </span>
              ))}
            </div>
          )}
          {parsed && parsed.errors.length > 0 && (
            <ul className={tried ? "cmd-errors shown" : "cmd-errors"} role={tried ? "alert" : undefined}>
              {parsed.errors.map((e) => (
                <li key={e}>{e}</li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
