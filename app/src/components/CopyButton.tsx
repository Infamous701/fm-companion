import { useEffect, useRef, useState } from "react";
import { copyText } from "../lib/clipboard";
import { CopiedIcon, CopyIcon } from "./Icons";

/** A small button that copies `text` to the clipboard, and shows a tick for a moment to say it did. */
export function CopyButton({ text, label }: { text: string; label: string }) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(timer.current), []);
  // Another person's profile (the arrows in the drawer): forget the tick.
  useEffect(() => setCopied(false), [text]);

  const copy = async () => {
    const ok = await copyText(text);
    setCopied(ok);
    window.clearTimeout(timer.current);
    if (ok) timer.current = window.setTimeout(() => setCopied(false), 1500);
  };

  return (
    <button
      type="button"
      className={copied ? "btn icon quiet copy-btn copied" : "btn icon quiet copy-btn"}
      onClick={copy}
      title={copied ? "Copied" : label}
      aria-label={label}
    >
      {copied ? <CopiedIcon /> : <CopyIcon />}
      <span className="visually-hidden" role="status">
        {copied ? "Copied" : ""}
      </span>
    </button>
  );
}
