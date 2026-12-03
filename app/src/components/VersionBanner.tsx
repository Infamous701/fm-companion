import { useState } from "react";
import { CopyButton } from "./CopyButton";

/**
 * The banner for a scan that could not read the running game's version (usually a game update the app has not
 * caught up with): a plain sentence, the technical reason behind Details, Copy for a bug report, and Try again.
 */
export function VersionBanner({ text, technical, onRetry }: { text: string; technical: string; onRetry: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="banner warn" role="alert">
      <span className="banner-body">
        <span>
          <strong>New game version.</strong> {text}
        </span>
        {open && technical && <code className="banner-detail">{technical}</code>}
      </span>
      <span className="banner-actions">
        {technical && (
          <>
            <button type="button" className="btn quiet" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
              {open ? "Hide details" : "Details"}
            </button>
            <CopyButton text={technical} label="Copy the details, for a bug report" />
          </>
        )}
        <button type="button" className="btn" onClick={onRetry}>
          Try again
        </button>
      </span>
    </div>
  );
}
