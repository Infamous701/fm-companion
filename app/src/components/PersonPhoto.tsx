import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { initials } from "../lib/initials";
import { createPhotoCache } from "../lib/photoCache";
import { forgetBadges } from "./Badge";
import { SilhouetteIcon } from "./Icons";

const photos = createPhotoCache((uid) => api.personPhoto(uid));

/** The pictures folder changed: photos (and badges) read from the old one must not be shown again. */
export const forgetPhotos = () => {
  photos.clear();
  forgetBadges();
};

/**
 * The picture the game shows for this person, read from its own graphics folder. Without one: their initials, in the
 * theme's accent colour (the same as the squad-number shirt beside the name).
 */
export function PersonPhoto({ uid, name }: { uid: number; name: string }) {
  const [shown, setShown] = useState<{ uid: number; url: string } | null>(null);

  useEffect(() => {
    let live = true;
    photos
      .get(uid)
      .then((url) => live && setShown(url ? { uid, url } : null))
      .catch(() => live && setShown(null));
    return () => {
      live = false;
    };
  }, [uid]);

  // A photo that arrived for the previous person is never shown for this one.
  const url = shown?.uid === uid ? shown.url : null;
  const letters = initials(name);
  return (
    <div className="person-photo">
      {url ? (
        <img src={url} alt={`Photo of ${name}`} />
      ) : letters ? (
        <span className="initials" title="No photo" aria-hidden="true">
          {letters}
        </span>
      ) : (
        <SilhouetteIcon />
      )}
    </div>
  );
}
