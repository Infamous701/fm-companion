import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { MODAL_CLOSE_MS, useCloseTransition } from "../lib/useAnimatedUnmount";
import { isTopModalLayer, useFocusTrap } from "../lib/useFocusTrap";

/**
 * Shared accessible modal portal: scrim backdrop, focus trap, Escape-to-close (respecting the top modal layer),
 * and smooth enter/exit transitions via `useCloseTransition`.
 */
export function Modal({
  onClose,
  className,
  backdropClassName,
  ariaLabel,
  ariaLabelledBy,
  ariaDescribedBy,
  children,
}: {
  onClose: () => void;
  className?: string;
  backdropClassName?: string;
  ariaLabel?: string;
  ariaLabelledBy?: string;
  ariaDescribedBy?: string;
  children: ReactNode | ((close: () => void) => ReactNode);
}) {
  const root = useRef<HTMLDivElement>(null);
  const layerId = useFocusTrap(root, "modal");
  const { closing, requestClose } = useCloseTransition(onClose, MODAL_CLOSE_MS);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.defaultPrevented && isTopModalLayer(layerId)) {
        e.preventDefault();
        requestClose();
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [layerId, requestClose]);

  const backdropCls = ["modal-backdrop", backdropClassName, closing ? "closing" : ""].filter(Boolean).join(" ");
  const modalCls = ["modal", className, closing ? "closing" : ""].filter(Boolean).join(" ");

  return createPortal(
    <>
      <div className={backdropCls} onClick={requestClose} />
      <div
        className={modalCls}
        role="dialog"
        aria-modal="true"
        aria-label={ariaLabel}
        aria-labelledby={ariaLabelledBy}
        aria-describedby={ariaDescribedBy}
        ref={root}
        tabIndex={-1}
      >
        {typeof children === "function" ? children(requestClose) : children}
      </div>
    </>,
    document.body,
  );
}
