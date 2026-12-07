import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { createPortal } from "react-dom";
import { formatNumber } from "../lib/format";
import { useShortlists } from "../lib/shortlists";
import { defaultList, listNameProblem, MAX_LIST_NAME, starAction, starTitle } from "../lib/shortlist";
import { hasBlockingModal } from "../lib/useFocusTrap";
import { ContextMenu, hasOpenContextMenu } from "./ContextMenu";
import { CheckIcon, DefaultMarkIcon, NewListIcon, StarIcon, TrashIcon } from "./Icons";

const typingIn = (t: EventTarget | null) => {
  const el = t as HTMLElement | null;
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable);
};

/**
 * The shortlist star. A click puts someone on no list on the default list; on someone already on a list it opens the
 * list menu, as a right-click always does. With `hotkey`, the S key does the same while the star is on screen (the
 * profile; a profile hidden under a club profile does not answer).
 */
export function Star({ uid, name, hotkey = false, size }: { uid: number; name: string; hotkey?: boolean; size?: number }) {
  const sl = useShortlists();
  const on = sl.listsOf(uid);
  const ref = useRef<HTMLButtonElement>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const openUnder = () => {
    const r = ref.current?.getBoundingClientRect();
    if (r) setMenu({ x: r.left, y: r.bottom + 4 });
  };
  const action = starAction(on, defaultList(sl.lists)?.id ?? null);
  const act = () => (action === "add" ? void sl.addDefault(uid) : action === "remove" ? void sl.removeDefault(uid) : openUnder());
  // the latest act, for the key handler (which is set up once)
  const actRef = useRef(act);
  actRef.current = act;

  useEffect(() => {
    if (!hotkey) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== "s" && e.key !== "S") return;
      if (e.ctrlKey || e.metaKey || e.altKey || e.repeat || typingIn(e.target)) return;
      if (hasBlockingModal() || hasOpenContextMenu()) return;
      // only the star that is on screen (offsetParent is null for one inside a hidden element)
      if (!ref.current || ref.current.offsetParent === null) return;
      e.preventDefault();
      actRef.current();
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [hotkey]);

  const pressed = on.length > 0;
  return (
    <>
      <button
        ref={ref}
        type="button"
        className={pressed ? "star on" : "star"}
        aria-pressed={pressed}
        aria-label={
          action === "remove" ? `${name} is on the default shortlist: remove` : pressed ? `${name} is on a shortlist: choose lists` : `Add ${name} to the default shortlist`
        }
        title={starTitle(on, sl.lists, hotkey)}
        onClick={(e) => {
          e.stopPropagation();
          act();
        }}
        onContextMenu={(e) => {
          e.preventDefault();
          e.stopPropagation();
          setMenu({ x: e.clientX, y: e.clientY });
        }}
      >
        <StarIcon filled={pressed} size={size} />
      </button>
      {menu && <ListMenu uid={uid} name={name} x={menu.x} y={menu.y} onClose={() => setMenu(null)} />}
    </>
  );
}

/** The lists one person is on, to tick on and off; a new list; off every list. */
export function ListMenu({ uid, name, x, y, onClose }: { uid: number; name: string; x: number; y: number; onClose: () => void }) {
  const sl = useShortlists();
  const on = sl.listsOf(uid);
  const [naming, setNaming] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const first = useRef<HTMLButtonElement>(null);
  useEffect(() => first.current?.focus(), []);

  const make = async () => {
    if (naming === null) return;
    const p = listNameProblem(naming, sl.lists);
    if (p) return setProblem(p);
    const id = await sl.create(naming.trim(), uid);
    if (id !== null) {
      setNaming(null);
      setProblem(null);
    }
  };
  const onNameKey = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void make();
    }
  };

  // in a portal (a list row may be animating, which would move a fixed panel), and stopping clicks from
  // reaching the row underneath (React passes them up through the portal)
  return createPortal(
    <div onClick={(e) => e.stopPropagation()} onContextMenu={(e) => e.stopPropagation()} onDoubleClick={(e) => e.stopPropagation()}>
      <ContextMenu
        x={x}
        y={y}
        label={`Shortlists for ${name}`}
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
        <div className="ctx-title">Shortlists</div>
        {sl.lists.length === 0 && <p className="ctx-note">No lists yet: make the first below.</p>}
        {sl.lists.map((l, i) => {
          const ticked = on.includes(l.id);
          return (
            <button
              key={l.id}
              ref={i === 0 ? first : undefined}
              type="button"
              className="ctx-item"
              role="menuitemcheckbox"
              aria-checked={ticked}
              onClick={() => void sl.set(uid, l.id, !ticked)}
            >
              <span className="ctx-lead tick">{ticked ? <CheckIcon /> : <span className="tick-box" />}</span>
              <span className="ctx-label">{l.name}</span>
              {l.is_default && (
                <span className="ctx-default" title="Default list: the star adds people here" role="img" aria-label="Default list">
                  <DefaultMarkIcon size={14} />
                </span>
              )}
              <span className="ctx-count">{formatNumber(l.players + l.staff)}</span>
            </button>
          );
        })}
        <div className="ctx-sep" role="separator" />
        {naming === null ? (
          <button
            type="button"
            className="ctx-item"
            role="menuitem"
            ref={sl.lists.length === 0 ? first : undefined}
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
              onKeyDown={onNameKey}
            />
            <button type="button" className="btn" onClick={() => void make()}>
              Add
            </button>
          </div>
        )}
        {on.length > 0 && (
          <button
            type="button"
            className="ctx-item"
            role="menuitem"
            onClick={() => {
              void sl.clear(uid, name);
              onClose();
            }}
          >
            <span className="ctx-lead">
              <TrashIcon />
            </span>
            Remove from all lists
          </button>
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
