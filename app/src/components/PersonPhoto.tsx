import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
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
 * The picture the game shows for this person, read from its own graphics folder when "Player & staff photos" is on in
 * Settings. Without one — or when photos are off — their initials, in the theme's accent colour (the same as the
 * squad-number shirt beside the name).
 */
export function PersonPhoto({ uid, name }: { uid: number; name: string }) {
  const { listPhotos } = useApp();
  const [shown, setShown] = useState<{ uid: number; url: string } | null>(null);

  useEffect(() => {
    if (!listPhotos) {
      setShown(null);
      return;
    }
    let live = true;
    photos
      .get(uid)
      .then((url) => live && setShown(url ? { uid, url } : null))
      .catch(() => live && setShown(null));
    return () => {
      live = false;
    };
  }, [uid, listPhotos]);

  // A photo that arrived for the previous person is never shown for this one.
  const url = listPhotos && shown?.uid === uid ? shown.url : null;
  const letters = initials(name);
  return (
    <div className="person-photo">
      {url ? (
        <img src={url} alt={`Photo of ${name}`} />
      ) : letters ? (
        <span className="initials" title={listPhotos ? "No photo" : undefined} aria-hidden="true">
          {letters}
        </span>
      ) : (
        <SilhouetteIcon />
      )}
    </div>
  );
}
