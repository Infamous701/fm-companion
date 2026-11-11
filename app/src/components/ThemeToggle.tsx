import type { Theme } from "../lib/theme";
import { MoonIcon, SunIcon } from "./Icons";

/** Light or dark (dark is the default). */
export function ThemeToggle({ theme, onChange }: { theme: Theme; onChange: (t: Theme) => void }) {
  return (
    <div className="theme-toggle" role="group" aria-label="Theme">
      <button aria-pressed={theme === "light"} aria-label="Light theme" title="Light theme" onClick={() => onChange("light")}>
        <SunIcon />
      </button>
      <button aria-pressed={theme === "dark"} aria-label="Dark theme" title="Dark theme" onClick={() => onChange("dark")}>
        <MoonIcon />
      </button>
    </div>
  );
}
