import { useState } from "react";
import { useApp } from "../lib/context";
import { initials } from "../lib/initials";
import { pictureUrl, type BadgeKind } from "../lib/pictures";

export { forgetBadges } from "../lib/pictures";

const WHAT: Record<BadgeKind, string> = { club: "badge", competition: "logo", nation: "flag" };

/**
 * A club's badge, a competition's logo or a nation's flag, read from the user's logo packs in the game's graphics
 * folder (nothing is copied), when "Badges, logos & flags" is on in Settings. It takes no room until the picture has
 * arrived, and shows nothing at all when off, when there is no ID, or when no pack has one, so the name beside it
 * simply stands alone and nothing jumps.
 */
export function Badge({ kind, uid, name, className }: { kind: BadgeKind; uid: number | null | undefined; name?: string | null; className?: string }) {
  const { listBadges } = useApp();
  const src = listBadges && uid != null ? pictureUrl(kind, uid) : null;
  const [loaded, setLoaded] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  if (!src || failed === src) return null;
  return (
    <img
      className={`pic pic-${kind}${loaded === src ? " loaded" : ""}${className ? ` ${className}` : ""}`}
      src={src}
      alt={name ? `${name} ${WHAT[kind]}` : ""}
      decoding="async"
      onLoad={() => setLoaded(src)}
      onError={() => setFailed(src)}
    />
  );
}

/**
 * A person's photo in a list row, squad table, search, compare or similar players: small and round, from the game's
 * graphics folder when "Player & staff photos" is on in Settings. Their initials hold the place, so every row lines up
 * and nothing moves when the photo arrives (it is drawn over them); with no photo — or when photos are off — the
 * initials circle stays.
 */
export function ListPhoto({ uid, name }: { uid: number; name: string }) {
  const { listPhotos } = useApp();
  const src = listPhotos ? pictureUrl("person", uid) : null;
  const [loaded, setLoaded] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  return (
    <span className="row-photo" aria-hidden="true">
      <span className="row-initials">{initials(name)}</span>
      {src && failed !== src && (
        <img
          className={loaded === src ? "loaded" : undefined}
          src={src}
          alt=""
          decoding="async"
          onLoad={() => setLoaded(src)}
          onError={() => setFailed(src)}
        />
      )}
    </span>
  );
}

/** A badge in a list row or the search dropdown (respects "Badges, logos & flags" via `Badge`). */
export function ListBadge(props: { kind: BadgeKind; uid: number | null | undefined; name?: string | null }) {
  return <Badge {...props} className="pic-cell" />;
}
