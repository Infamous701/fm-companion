import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { createPortal } from "react-dom";
import { formatNumber } from "../lib/format";
import { bulkMessage, confirmLabel, confirmQuestion, MAX_BULK, targetLists, whoText, type BulkKind } from "../lib/selection";
import { MAX_COMPARE, MIN_COMPARE } from "../lib/compare";
import { listNameProblem, MAX_LIST_NAME } from "../lib/shortlist";
import { useShortlists } from "../lib/shortlists";
import { ContextMenu } from "./ContextMenu";
import { ChevronDownIcon, CloseIcon, NewListIcon } from "./Icons";

type Menu = { kind: "add" | "move"; x: number; y: number };
/** Where the people would go: a list that exists, or one the confirmation will make. */
type Target = { id: number; name: string } | { newName: string };
/** An action waiting for the user to confirm it. */
type Pending = { kind: BulkKind; target: Target | null };

/**
 * The actions for ticked rows, in the title row of a Shortlists table: add them to another list, move them (from the
 * list being looked at), or take them off it (off every list when looking at all of them). Each one asks first, in
 * place ("Move 3 people to Next? Move | Cancel"; Enter goes ahead, Escape cancels), and afterwards stays a few seconds
 * to say what it did.
 */
export function SelectionBar({
  selected,
  total,
  current,
  manage = true,
  notice,
  onUndo,
  nameOf,
  onSelectAll,
  onCompare,
  onClear,
  onDone,
  onDismiss,
}: {
  selected: ReadonlySet<number>;
  /** How many people the table matches in all (for "select all"). */
  total: number;
  /** The list being looked at, or null for all lists. */
  current: number | null;
  /** On the Shortlists screen: Move and Remove are offered too. Elsewhere only Compare and Add to…. */
  manage?: boolean;
  notice: string | null;
  /** Optional 8-second Undo handler for the last bulk action. */
  onUndo?: (() => Promise<void>) | null;
  /** A person's name, when known (the rows on the page shown), so a confirmation can name a few people. */
  nameOf: (uid: number) => string | undefined;
  /** Ticks everyone the table matches, on every page. */
  onSelectAll: () => Promise<void>;
  /** Opens a side-by-side comparison of the ticked people (offered for two to five). */
  onCompare?: () => void;
  onClear: () => void;
  /** An action went through: the sentence to show (and optional Undo callback); the selection should be cleared. */
  onDone: (text: string, undo?: () => Promise<void>) => void;
  onDismiss: () => void;
}) {
  const sl = useShortlists();
  const [menu, setMenu] = useState<Menu | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [busy, setBusy] = useState(false);
  const [picking, setPicking] = useState(false);
  const [selectError, setSelectError] = useState<string | null>(null);
  const confirmRef = useRef<HTMLButtonElement>(null);
  const n = selected.size;
  const currentName = sl.lists.find((l) => l.id === current)?.name ?? null;

  // the question is about these people: ticking or unticking someone withdraws it
  useEffect(() => {
    setPending(null);
    setSelectError(null);
  }, [selected]);
  // Enter (on the focused button) goes ahead; Escape cancels
  useEffect(() => {
    if (!pending) return;
    confirmRef.current?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setPending(null);
      }
    };
    document.addEventListener("keydown", key, true);
    return () => document.removeEventListener("keydown", key, true);
  }, [pending]);

  if (n === 0 && !notice) return null;

  const uids = () => [...selected];
  const finish = (kind: BulkKind, changed: number | null, listName: string | null, undo?: () => Promise<void>) => {
    setBusy(false);
    setMenu(null);
    setPending(null);
    if (changed !== null) onDone(bulkMessage(kind, changed, n, listName), changed > 0 ? undo : undefined);
  };
  /** Goes ahead with the pending action. */
  const run = async () => {
    if (!pending) return;
    setBusy(true);
    const ids = uids();
    if (pending.kind === "remove") {
      const saved = sl.entriesOf(ids, current);
      const changed = await sl.removeMany(ids, current);
      return finish(
        "remove",
        changed,
        currentName,
        saved.length > 0 ? async () => void (await sl.restoreEntries(saved)) : undefined,
      );
    }
    let target = pending.target;
    let createdListId: number | null = null;
    if (target && "newName" in target) {
      const id = await sl.create(target.newName);
      if (id === null) return setBusy(false);
      createdListId = id;
      target = { id, name: target.newName };
    }
    if (!target || !("id" in target)) return setBusy(false);
    const targetId = target.id;
    if (pending.kind === "add") {
      const newlyAdded = ids.filter((u) => !sl.listsOf(u).includes(targetId));
      const changed = await sl.addMany(ids, targetId);
      return finish(
        "add",
        changed,
        target.name,
        newlyAdded.length > 0
          ? async () => {
              await sl.removeMany(newlyAdded, targetId);
              if (createdListId !== null) await sl.remove(createdListId);
            }
          : undefined,
      );
    }
    if (current === null) return setBusy(false);
    const fromEntries = sl.entriesOf(ids, current);
    const newlyOnTo = ids.filter((u) => sl.listsOf(u).includes(current) && !sl.listsOf(u).includes(targetId));
    const changed = await sl.moveMany(ids, current, targetId);
    return finish(
      "move",
      changed,
      target.name,
      fromEntries.length > 0
        ? async () => {
            if (newlyOnTo.length > 0) await sl.removeMany(newlyOnTo, targetId);
            await sl.restoreEntries(fromEntries);
            if (createdListId !== null) await sl.remove(createdListId);
          }
        : undefined,
    );
  };
  const open = (kind: "add" | "move", el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    setMenu({ kind, x: r.left, y: r.bottom + 4 });
  };
  const ask = (kind: BulkKind, target: Target | null) => {
    setMenu(null);
    setPending({ kind, target });
  };

  const question = pending
    ? confirmQuestion(
        pending.kind,
        whoText(n, n <= 3 ? uids().map(nameOf) : []),
        pending.target ? ("newName" in pending.target ? `new list ${pending.target.newName}` : pending.target.name) : null,
        pending.kind === "add" ? null : currentName,
      )
    : "";

  return (
    <div className="sel-bar" role="region" aria-label="Selected people">
      {n > 0 && pending ? (
        <div role="alertdialog" aria-label={question} style={{ display: "contents" }}>
          <span
            className="sel-question"
            title={pending.kind === "remove" && current === null ? "They stay in the game: only your shortlists change." : question}
          >
            {question}
          </span>
          {sl.error && (
            <span className="sel-problem" role="alert">
              {sl.error}
            </span>
          )}
          <button
            type="button"
            ref={confirmRef}
            className={pending.kind === "remove" ? "btn bad" : "btn primary"}
            disabled={busy}
            onClick={() => void run()}
          >
            {confirmLabel(pending.kind)}
          </button>
          <button type="button" className="btn quiet" disabled={busy} onClick={() => setPending(null)}>
            Cancel
          </button>
        </div>
      ) : n > 0 ? (
        <>
          <strong className="sel-count">{formatNumber(n)} selected</strong>
          {n < total && total <= MAX_BULK && (
            <button
              className="btn quiet"
              disabled={picking}
              onClick={async () => {
                setPicking(true);
                setSelectError(null);
                try {
                  await onSelectAll();
                } catch (e) {
                  setSelectError(e instanceof Error ? e.message : String(e));
                } finally {
                  setPicking(false);
                }
              }}
            >
              {picking ? "Selecting…" : `Select all ${formatNumber(total)}`}
            </button>
          )}
          {selectError && (
            <span className="sel-problem" role="alert">
              {selectError}
            </span>
          )}
          <span className="sel-sep" aria-hidden="true" />
          {onCompare && n >= MIN_COMPARE && (
            <button
              className="btn"
              disabled={n > MAX_COMPARE}
              onClick={onCompare}
              title={n > MAX_COMPARE ? `Compare up to ${MAX_COMPARE} people at a time` : "Compare them side by side"}
            >
              Compare
            </button>
          )}
          <button type="button" className="btn" disabled={busy} aria-haspopup="menu" aria-expanded={menu?.kind === "add"} onClick={(e) => open("add", e.currentTarget)}>
            Add to… <ChevronDownIcon />
          </button>
          {manage && current !== null && (
            <button type="button" className="btn" disabled={busy} aria-haspopup="menu" aria-expanded={menu?.kind === "move"} onClick={(e) => open("move", e.currentTarget)}>
              Move to… <ChevronDownIcon />
            </button>
          )}
          {manage && (
            <button
              className="btn"
              disabled={busy}
              onClick={() => ask("remove", null)}
              title={current !== null ? "Remove from this list" : "Remove from all lists"}
              aria-label={current !== null ? "Remove from this list" : "Remove from all lists"}
            >
              Remove
            </button>
          )}
          {sl.error && (
            <span className="sel-problem" role="alert">
              {sl.error}
            </span>
          )}
          <button className="btn quiet icon" onClick={onClear} aria-label="Clear the selection" title="Clear the selection">
            <CloseIcon />
          </button>
        </>
      ) : (
        <>
          <span className="sel-notice" role="status">
            {notice}
          </span>
          {onUndo && (
            <button
              type="button"
              className="btn sel-undo"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                const runUndo = onUndo;
                onDismiss();
                try {
                  await runUndo();
                } finally {
                  setBusy(false);
                }
              }}
            >
              Undo
            </button>
          )}
          <button className="btn quiet icon" onClick={onDismiss} aria-label="Dismiss" title="Dismiss">
            <CloseIcon />
          </button>
        </>
      )}
      {menu && (
        <TargetMenu
          x={menu.x}
          y={menu.y}
          label={menu.kind === "add" ? "Add the selected people to" : "Move the selected people to"}
          current={current}
          onClose={() => setMenu(null)}
          onPick={(id, name) => ask(menu.kind, { id, name })}
          // a new list is made only when the question is confirmed
          onNew={async (name) => {
            ask(menu.kind, { newName: name });
            return true;
          }}
        />
      )}
    </div>
  );
}

/**
 * The tick box in the heading above the names: ticks the whole page, or clears it when it is all ticked; a dash when
 * only some of it is. It stops the heading's own drag and sort from starting.
 */
export function SelectAllBox({
  state,
  disabled = false,
  onToggle,
}: {
  state: "none" | "some" | "all";
  disabled?: boolean;
  onToggle: () => void;
}) {
  return (
    <input
      type="checkbox"
      className="row-check head-check"
      disabled={disabled}
      ref={(el) => {
        if (el) el.indeterminate = state === "some";
      }}
      checked={state === "all"}
      onChange={onToggle}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      aria-label={state === "all" ? "Clear the ticks on this page" : "Tick everyone on this page"}
      title={state === "all" ? "Clear the ticks on this page" : "Tick everyone on this page"}
    />
  );
}

/** The lists to pick from (all but the one being looked at, the default first), and a new one. */
function TargetMenu({
  x,
  y,
  label,
  current,
  onClose,
  onPick,
  onNew,
}: {
  x: number;
  y: number;
  label: string;
  current: number | null;
  onClose: () => void;
  onPick: (id: number, name: string) => void;
  onNew: (name: string) => Promise<boolean>;
}) {
  const sl = useShortlists();
  const [naming, setNaming] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const targets = targetLists(sl.lists, current);

  const make = async () => {
    if (naming === null) return;
    const p = listNameProblem(naming, sl.lists);
    if (p) return setProblem(p);
    await onNew(naming.trim());
  };
  const onKey = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void make();
    }
  };
  const first = useRef<HTMLButtonElement>(null);
  useEffect(() => first.current?.focus(), []);

  // in a portal and stopping clicks, as the star's menu does (the bar sits over a table whose rows take clicks)
  return createPortal(
    <div onClick={(e) => e.stopPropagation()} onContextMenu={(e) => e.stopPropagation()}>
      <ContextMenu
        x={x}
        y={y}
        label={label}
        onEscape={
          naming !== null
            ? () => {
                setNaming(null);
                setProblem(null);
                return true;
              }
            : undefined
        }
        onClose={onClose}
      >
        <div className="ctx-title">{label}</div>
        {targets.map((l, i) => (
          <button key={l.id} ref={i === 0 ? first : undefined} type="button" className="ctx-item" role="menuitem" onClick={() => onPick(l.id, l.name)}>
            <span className="ctx-label">{l.name}</span>
            <span className="ctx-count">{formatNumber(l.players + l.staff)}</span>
          </button>
        ))}
        {targets.length > 0 && <div className="ctx-sep" role="separator" />}
        {naming === null ? (
          <button
            type="button"
            className="ctx-item"
            role="menuitem"
            ref={targets.length === 0 ? first : undefined}
            onClick={() => {
              setNaming("");
              setProblem(null);
            }}
          >
            <span className="ctx-lead">
              <NewListIcon />
            </span>
            New list…
          </button>
        ) : (
          <div className="ctx-new">
            <input
              autoFocus
              className="ctx-input"
              placeholder="Name, then Enter"
              aria-label="Name of the new list"
              maxLength={MAX_LIST_NAME}
              value={naming}
              onChange={(e) => {
                setNaming(e.target.value);
                setProblem(null);
              }}
              onKeyDown={onKey}
            />
            <button type="button" className="btn" onClick={() => void make()}>
              Add
            </button>
          </div>
        )}
        {(problem ?? sl.error) && (
          <p className="ctx-note bad" role="alert">
            {problem ?? sl.error}
          </p>
        )}
      </ContextMenu>
    </div>,
    document.body,
  );
}
