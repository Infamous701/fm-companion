// The compare tray: people picked from any profile or squad, up to five of one kind, to compare side by side. What
// goes in, why something cannot, and the words for the button. Pure; unit-tested.

import { MAX_COMPARE } from "./compare";

export type TrayKind = "player" | "staff";

export interface TrayItem {
  uid: number;
  kind: TrayKind;
  name: string;
}

/** Why someone cannot go in the tray now: it is full, or holds the other kind (players and staff are not mixed). */
export type TrayBlock = "full" | "other-kind";

export function trayBlock(items: readonly TrayItem[], item: Pick<TrayItem, "uid" | "kind">): TrayBlock | null {
  if (items.some((i) => i.uid === item.uid)) return null; // already in: it can be taken out
  if (items.length > 0 && items[0].kind !== item.kind) return "other-kind";
  return items.length >= MAX_COMPARE ? "full" : null;
}

/** The tray with the person put in, or taken out when already there; unchanged when blocked. */
export function toggledInTray(items: readonly TrayItem[], item: TrayItem): TrayItem[] {
  if (items.some((i) => i.uid === item.uid)) return items.filter((i) => i.uid !== item.uid);
  return trayBlock(items, item) ? [...items] : [...items, item];
}

/** The button's tooltip. */
export function trayTitle(items: readonly TrayItem[], item: Pick<TrayItem, "uid" | "kind">, name: string): string {
  if (items.some((i) => i.uid === item.uid)) return `Take ${name} out of the compare tray`;
  const block = trayBlock(items, item);
  if (block === "full") return `The compare tray holds ${MAX_COMPARE} people: take someone out first`;
  if (block === "other-kind") return `The compare tray holds ${items[0].kind === "player" ? "players" : "staff"}: players and staff are compared separately`;
  return `Add ${name} to the compare tray`;
}
