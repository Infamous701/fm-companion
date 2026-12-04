// The Players, Staff and Clubs tables open things from links in a row (the name, the club, the nation), not from a
// click anywhere on the row. The table provides what each link opens; the cells only say which link they are.

import { createContext, useContext } from "react";

/** A club or a nation, opened in the drawer over the list. */
export interface Place {
  kind: "club" | "nation";
  uid: number;
}

export interface RowNav {
  /** Opens the row's own profile (a player on Players, a club on Clubs). */
  openRow?: (uid: number) => void;
  /** Opens a club or a nation named in a row. */
  openPlace?: (place: Place) => void;
}

const RowNavContext = createContext<RowNav>({});

export const RowNavProvider = RowNavContext.Provider;
export const useRowNav = (): RowNav => useContext(RowNavContext);

/** The row ↑ or ↓ moves to from row `from` of `count`; null for any other key or past either end. */
export function stepRow(from: number, count: number, key: string): number | null {
  const to = key === "ArrowDown" ? from + 1 : key === "ArrowUp" ? from - 1 : null;
  return to === null || to < 0 || to >= count ? null : to;
}
