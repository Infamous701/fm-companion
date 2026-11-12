// Copying text to the clipboard. The browser's clipboard needs a secure page and a click; an older route
// (select the text in a hidden box and "copy") covers a webview where it is not allowed. Never throws.

export interface ClipboardEnv {
  /** `navigator.clipboard.writeText`, if the page has it. */
  write?: (text: string) => Promise<void>;
  /** The older route; true if it copied. */
  legacy?: (text: string) => boolean;
}

function legacyCopy(text: string): boolean {
  try {
    const box = document.createElement("textarea");
    box.value = text;
    box.setAttribute("readonly", "");
    box.style.cssText = "position:fixed;top:0;left:0;opacity:0;pointer-events:none";
    document.body.appendChild(box);
    box.select();
    const ok = document.execCommand("copy");
    box.remove();
    return ok;
  } catch {
    return false;
  }
}

const defaultEnv = (): ClipboardEnv => ({
  write: typeof navigator !== "undefined" && navigator.clipboard?.writeText ? (t) => navigator.clipboard.writeText(t) : undefined,
  legacy: legacyCopy,
});

/** True if the text was copied. */
export async function copyText(text: string, env: ClipboardEnv = defaultEnv()): Promise<boolean> {
  if (env.write) {
    try {
      await env.write(text);
      return true;
    } catch {
      // not allowed here: fall through to the older route
    }
  }
  return env.legacy ? env.legacy(text) : false;
}
