import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { listen } from "@tauri-apps/api/event";
import { api } from "../lib/api";
import { CLOSE_TITLE, closeDetail } from "../lib/closeConfirm";
import { useApp } from "../lib/context";
import { isTopModalLayer, useFocusTrap } from "../lib/useFocusTrap";

/**
 * Asks "Close FM Companion?" when the window's X or Alt+F4 would close the app, so a stray click does not shut it.
 * Enter or Close closes; Escape, Cancel or a click outside keeps the app open. "Don't ask again" turns the question off
 * (Settings, "Ask before closing", turns it back on). While the setting is off, or before the settings are read, the
 * window closes at once.
 */
export function CloseConfirm() {
  const { confirmClose, setConfirmClose, settingsLoaded, scan } = useApp();
  const [open, setOpen] = useState(false);
  const [dontAsk, setDontAsk] = useState(false);

  // listen first, then tell the app to ask: a close is never held while nothing here can show the question
  useEffect(() => {
    if (!settingsLoaded || !confirmClose) {
      api.closeGuardSet(false).catch(() => {});
      return;
    }
    let cancelled = false;
    const unlisten = listen("close-requested", () => {
      if (cancelled) return;
      api.closeGuardAnswered().catch(() => {});
      setOpen(true);
    });
    unlisten
      .then(() => {
        if (!cancelled) api.closeGuardSet(true).catch(() => {});
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      api.closeGuardSet(false).catch(() => {});
      void unlisten.then((f) => f()).catch(() => {});
    };
  }, [settingsLoaded, confirmClose]);

  if (!open) return null;
  const cancel = () => {
    setOpen(false);
    setDontAsk(false);
  };
  const close = () => {
    if (dontAsk) setConfirmClose(false);
    api.closeConfirmed().catch(() => {});
  };
  return <CloseDialog running={scan?.running ?? false} dontAsk={dontAsk} onDontAsk={setDontAsk} onClose={close} onCancel={cancel} />;
}

function CloseDialog({
  running,
  dontAsk,
  onDontAsk,
  onClose,
  onCancel,
}: {
  running: boolean;
  dontAsk: boolean;
  onDontAsk: (on: boolean) => void;
  onClose: () => void;
  onCancel: () => void;
}) {
  const root = useRef<HTMLDivElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const layerId = useFocusTrap(root, "modal");

  useEffect(() => {
    closeButton.current?.focus();
  }, []);

  // Escape keeps the app open
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.defaultPrevented && isTopModalLayer(layerId)) {
        e.preventDefault();
        onCancel();
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [layerId, onCancel]);

  return createPortal(
    <>
      <div className="modal-backdrop close-confirm-backdrop" onClick={onCancel} />
      <div className="modal close-confirm" role="dialog" aria-modal="true" aria-labelledby="close-confirm-title" aria-describedby="close-confirm-detail" ref={root} tabIndex={-1}>
        <h2 id="close-confirm-title">{CLOSE_TITLE}</h2>
        <p id="close-confirm-detail" className="muted">
          {closeDetail(running)}
        </p>
        <label className="close-confirm-check">
          <input type="checkbox" checked={dontAsk} onChange={(e) => onDontAsk(e.target.checked)} />
          Don't ask again
        </label>
        <div className="close-confirm-actions">
          <button type="button" className="btn" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="btn primary" ref={closeButton} onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </>,
    document.body,
  );
}
