// The full names of the position codes, the way FM writes them. Pure; unit-tested.

import { t } from "../i18n";

export const POSITION_NAMES: Record<string, string> = {
  GK: "Goalkeeper",
  DL: "Defender (Left)",
  DC: "Defender (Centre)",
  DR: "Defender (Right)",
  WBL: "Wing Back (Left)",
  WBR: "Wing Back (Right)",
  SW: "Sweeper",
  DM: "Defensive Midfielder",
  ML: "Midfielder (Left)",
  MC: "Midfielder (Centre)",
  MR: "Midfielder (Right)",
  AML: "Attacking Midfielder (Left)",
  AMC: "Attacking Midfielder (Centre)",
  AMR: "Attacking Midfielder (Right)",
  ST: "Striker",
};

/** The full name of a position, or the code itself if it is not one we know. */
export const positionName = (code: string): string => {
  const fallback = POSITION_NAMES[code];
  return fallback ? t(`fm:positions.${code}`, { defaultValue: fallback }) : code;
};
