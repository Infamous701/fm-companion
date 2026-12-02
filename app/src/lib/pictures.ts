// Addresses of club badges, competition logos and nation flags. The app serves them itself, from the user's logo
// packs, at pic://club/676 and so on (the window sees http://pic.localhost/club%2F676 on Windows), so a list page's
// dozens of pictures load side by side and the window caches them. Pure apart from `pictureUrl`; unit-tested.

import { convertFileSrc } from "@tauri-apps/api/core";

export type BadgeKind = "club" | "competition" | "nation";
/** What a picture is of: a person's photo, a badge, or a 2D home kit. */
export type PicKind = BadgeKind | "person" | "kit";

/** The group names the packs (and the app's `pic` address) use. */
const GROUP: Record<PicKind, string> = { person: "person", club: "club", competition: "comp", nation: "nation", kit: "kit" };

/** The path of a picture inside the `pic` address: `person/7458500`, `club/676`, `comp/11`, `nation/765`. */
export const picturePath = (kind: PicKind, uid: number): string => `${GROUP[kind]}/${uid}`;

// Bumped when the pictures folder changes, so the window does not show a picture it cached from the old folder.
let generation = 0;

/** The pictures folder changed: ask for every badge again. */
export const forgetBadges = () => {
  generation += 1;
};

/** The address of a picture, or null outside the app (a plain browser has no `pic` address). */
export function pictureUrl(kind: PicKind, uid: number): string | null {
  try {
    const url = convertFileSrc(picturePath(kind, uid), "pic");
    return generation > 0 ? `${url}?g=${generation}` : url;
  } catch {
    return null;
  }
}
