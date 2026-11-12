// What the Photos card says about where pictures are read from. Pure; unit-tested.

import type { PhotosSource, PhotosStatus } from "../bindings";
import { formatNumber } from "./format";

export type PhotosTone = "ok" | "busy" | "warn" | "problem";

export interface PhotosView {
  tone: PhotosTone;
  headline: string;
  /** A second line: what to do, or where the folder came from. */
  detail?: string;
  /** Whether "Use automatic" does anything: only after the user has chosen a folder. */
  canUseAutomatic: boolean;
  /** The folder in use, for display. */
  folder?: string;
}

const SOURCE_TEXT: Record<PhotosSource, string> = {
  chosen: "Chosen by you",
  environment: "Set by the FM_GRAPHICS environment variable",
  automatic: "Found automatically",
  none: "",
};

export function describePhotos(s: PhotosStatus): PhotosView {
  const canUseAutomatic = s.chosen != null;
  if (s.folder == null) {
    return s.chosen != null
      ? {
          tone: "problem",
          headline: "The folder you chose can no longer be found",
          detail: `${s.chosen}. Choose it again, or use the automatic folder.`,
          canUseAutomatic,
        }
      : {
          tone: "warn",
          headline: "No graphics folder found",
          detail: "Choose the folder where Football Manager keeps its pictures, usually Documents\\Sports Interactive\\Football Manager 27\\graphics.",
          canUseAutomatic,
        };
  }
  if (s.mapped == null) return { tone: "busy", headline: "Reading the picture packs…", detail: SOURCE_TEXT[s.source], canUseAutomatic, folder: s.folder };
  if (s.mapped === 0) {
    return {
      tone: "warn",
      headline: "No picture packs found in this folder",
      detail: "Choose the graphics folder itself, or a pack's folder: the pictures are found through the config.xml files inside.",
      canUseAutomatic,
      folder: s.folder,
    };
  }
  return {
    tone: "ok",
    headline: `${formatNumber(s.mapped)} people have a picture`,
    detail: SOURCE_TEXT[s.source],
    canUseAutomatic,
    folder: s.folder,
  };
}
