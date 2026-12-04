// Asking before the app closes: the setting and what the question says. Pure; unit-tested.

/** The setting's key in the database; "off" turns the question off, anything else (or nothing) leaves it on. */
export const CONFIRM_CLOSE_KEY = "confirm_close";

export function confirmCloseFromSetting(value: string | null | undefined): boolean {
  return value !== "off";
}

export const CLOSE_TITLE = "Close FM Companion?";

/** The line under the question: a running scan is stopped, and a stopped scan writes nothing. */
export function closeDetail(scanRunning: boolean): string {
  return scanRunning
    ? "A scan of the game is running. Closing stops it, and the database stays as it was before the scan."
    : "You can turn this question off in Settings.";
}
