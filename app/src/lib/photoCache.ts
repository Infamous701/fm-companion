// Photos found so far, so stepping through players (arrow keys) does not read the same file again.
// A person with no photo is NOT remembered: the user may run a picture tool and expect it to show up.

export interface PhotoCache {
  get(uid: number): Promise<string | null>;
  /** Forgets every photo, e.g. after the pictures folder changed. */
  clear(): void;
}

/** `load` reads one photo; at most `max` found photos are kept, the oldest dropped first. */
export function createPhotoCache(load: (uid: number) => Promise<string | null>, max = 200): PhotoCache {
  const found = new Map<number, string>();
  const inflight = new Map<number, Promise<string | null>>();
  return {
    clear() {
      found.clear();
    },
    get(uid) {
      const hit = found.get(uid);
      if (hit !== undefined) {
        found.delete(uid); // re-insert: most recently used last
        found.set(uid, hit);
        return Promise.resolve(hit);
      }
      const pending = inflight.get(uid);
      if (pending) return pending;
      const p = load(uid)
        .then((url) => {
          if (url) {
            found.set(uid, url);
            if (found.size > max) found.delete(found.keys().next().value as number);
          }
          return url;
        })
        .finally(() => inflight.delete(uid));
      inflight.set(uid, p);
      return p;
    },
  };
}
