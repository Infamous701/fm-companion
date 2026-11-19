// How a profile asks the app to take the user somewhere else (a club's profile from a player's). The shell provides
// it; where nothing provides it, or where the place is already on screen (a player opened inside a club profile), a
// name is plain text and not a link.

import { createContext, useContext } from "react";

export interface Nav {
  /** Opens this club's profile on the Clubs screen. */
  openClub?: (uid: number) => void;
  /** Opens this nation's national teams on the Nations screen. */
  openNation?: (uid: number) => void;
}

const NavContext = createContext<Nav>({});

export const NavProvider = NavContext.Provider;
export const useNav = (): Nav => useContext(NavContext);
