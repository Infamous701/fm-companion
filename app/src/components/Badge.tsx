import { useState } from "react";
import { useApp } from "../lib/context";
import { initials } from "../lib/initials";
import { pictureUrl, type BadgeKind } from "../lib/pictures";

export { forgetBadges } from "../lib/pictures";

const WHAT: Record<BadgeKind, string> = { club: "badge", competition: "logo", nation: "flag" };

/**
 * A club's badge, a competition's logo or a nation's flag, read from the user's logo packs in the game's graphics
 * folder (nothing is copied). It takes no room until the picture has arrived, and shows nothing at all when there is
 * no ID or no pack has one, so the name beside it simply stands alone and nothing jumps.
 */
export function Badge({ kind, uid, name, className }: { kind: BadgeKind; uid: number | null | undefined; name?: string | null; className?: string }) {
  const src = uid == null ? null : pictureUrl(kind, uid);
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
 * A person's photo in a list row, a squad table or the search: small and round, from the game's graphics folder, only
 * when "Photos in lists" is on in Settings. Their initials hold the place, so every row lines up and nothing moves
 * when the photo arrives (it is drawn over them); with no photo the initials stay.
 */
export function ListPhoto({ uid, name, always = false }: { uid: number; name: string; always?: boolean }) {
  const { listPhotos } = useApp();
  const show = always || listPhotos;
  const src = show ? pictureUrl("person", uid) : null;
  const [loaded, setLoaded] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  if (!show) return null;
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

/** A badge in a list row or the search dropdown: small, and only when "Badges in lists" is on in Settings. */
export function ListBadge(props: { kind: BadgeKind; uid: number | null | undefined; name?: string | null }) {
  const { listBadges } = useApp();
  return listBadges ? <Badge {...props} className="pic-cell" /> : null;
}
