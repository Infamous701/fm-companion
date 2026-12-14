// How a profile asks the app to take the user somewhere else (a club's profile from a player's). The shell provides
// it; where nothing provides it, or where the place is already on screen (a player opened inside a club profile), a
// name is plain text and not a link.

import { createContext, useContext } from "react";
import type { Filter, Sort } from "../bindings";

export interface Nav {
  /** Opens this player's profile. */
  openPlayer?: (uid: number) => void;
  /** Opens this club's profile on the Clubs screen. */
  openClub?: (uid: number) => void;
  /** Opens this nation's national teams on the Nations screen. */
  openNation?: (uid: number) => void;
  /** Opens the Players screen with these filters, optional extra columns and an optional sort. */
  openPlayers?: (filters: Filter[], columns?: string[], sort?: Sort) => void;
  /** Opens the Staff screen with these filters, optional extra columns and an optional sort. */
  openStaff?: (filters: Filter[], columns?: string[], sort?: Sort) => void;
}

const NavContext = createContext<Nav>({});

export const NavProvider = NavContext.Provider;
export const useNav = (): Nav => useContext(NavContext);
