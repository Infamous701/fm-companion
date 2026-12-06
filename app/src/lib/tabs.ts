// Keyboard movement in a tab list (WAI-ARIA tabs: arrows wrap, Home and End jump). Pure; unit-tested.

import type { KeyboardEvent as ReactKeyboardEvent } from "react";

/** The tab a key moves to from `current`, or `null` if the key does not move between tabs. */
export function tabForKey<T>(tabs: readonly T[], current: T, key: string): T | null {
  const i = tabs.indexOf(current);
  if (i < 0 || tabs.length === 0) return null;
  switch (key) {
    case "ArrowRight":
      return tabs[(i + 1) % tabs.length];
    case "ArrowLeft":
      return tabs[(i - 1 + tabs.length) % tabs.length];
    case "Home":
      return tabs[0];
    case "End":
      return tabs[tabs.length - 1];
    default:
      return null;
  }
}

/** WAI-ARIA radiogroup keyboard handler: Arrow keys wrap across enabled radios, Home/End jump, and focus + activate. */
export function radioGroupKeyDown(e: ReactKeyboardEvent<HTMLElement>): void {
  const key = e.key === "ArrowDown" ? "ArrowRight" : e.key === "ArrowUp" ? "ArrowLeft" : e.key;
  if (key !== "ArrowRight" && key !== "ArrowLeft" && key !== "Home" && key !== "End") return;
  const radios = Array.from(e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="radio"]:not(:disabled)'));
  if (radios.length <= 1) return;
  const current = radios.find((el) => el === document.activeElement) ?? radios.find((el) => el.getAttribute("aria-checked") === "true") ?? radios[0];
  const next = tabForKey(radios, current, key);
  if (!next || next === current) return;
  e.preventDefault();
  next.focus();
  next.click();
}

/** Keyboard handler for segmented switches and tablists: Arrow keys wrap across enabled buttons, Home/End jump. */
export function segmentKeyDown(e: ReactKeyboardEvent<HTMLElement>): void {
  if (e.key !== "ArrowRight" && e.key !== "ArrowLeft" && e.key !== "Home" && e.key !== "End") return;
  const buttons = Array.from(e.currentTarget.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
  if (buttons.length <= 1) return;
  const current =
    buttons.find((el) => el === document.activeElement) ??
    buttons.find((el) => el.getAttribute("aria-selected") === "true" || el.getAttribute("aria-pressed") === "true") ??
    buttons[0];
  const next = tabForKey(buttons, current, e.key);
  if (!next || next === current) return;
  e.preventDefault();
  next.focus();
  next.click();
}
