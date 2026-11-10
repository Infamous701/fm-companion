import { useCallback, useEffect, useState } from "react";
import type { PersonHit, PlayerProfile, StaffProfile, VerificationCounts, VerificationEntry } from "../bindings";
import { PlayerProfileView } from "../components/PlayerProfileView";
import { StaffProfileView } from "../components/StaffProfileView";
import { VerifyBar } from "../components/VerifyBar";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { useDebounced } from "../lib/useDebounced";

/** How many people to check against the game before the stored data counts as spot-checked. */
const TARGET = 20;

type Shown =
  | { state: "none" }
  | { state: "loading" }
  | { state: "missing"; uid: number }
  | { state: "player"; value: PlayerProfile }
  | { state: "staff"; value: StaffProfile };

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function Verify() {
  const { layout, dataVersion } = useApp();
  const [text, setText] = useState("");
  const query = useDebounced(text.trim(), 250);
  const [hits, setHits] = useState<PersonHit[] | null>(null);
  const [selected, setSelected] = useState<{ uid: number; staff: boolean } | null>(null);
  const [shown, setShown] = useState<Shown>({ state: "none" });
  const [counts, setCounts] = useState<VerificationCounts | null>(null);
  const [checked, setChecked] = useState<VerificationEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // bumped after a mark is saved, so the results list and the profile read it again
  const [nonce, setNonce] = useState(0);

  // search
  useEffect(() => {
    let cancelled = false;
    if (query.length === 0) {
      setHits(null);
      return;
    }
    api
      .searchPeople(query)
      .then((h) => !cancelled && setHits(h))
      .catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [query, nonce, dataVersion]);

  // the person being shown
  useEffect(() => {
    let cancelled = false;
    if (!selected) {
      setShown({ state: "none" });
      return;
    }
    setShown((s) => (s.state === "none" ? { state: "loading" } : s));
    const load = selected.staff
      ? api.staffProfile(selected.uid).then((v) => (v ? ({ state: "staff", value: v } as Shown) : ({ state: "missing", uid: selected.uid } as Shown)))
      : api.playerProfile(selected.uid).then((v) => (v ? ({ state: "player", value: v } as Shown) : ({ state: "missing", uid: selected.uid } as Shown)));
    load.then((s) => !cancelled && setShown(s)).catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [selected, nonce, dataVersion]);

  // what has been checked so far
  useEffect(() => {
    let cancelled = false;
    Promise.all([api.verificationCounts(), api.verifications()])
      .then(([c, list]) => {
        if (!cancelled) {
          setCounts(c);
          setChecked(list);
        }
      })
      .catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [nonce, dataVersion]);

  const act = useCallback(async (f: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await f();
      setNonce((n) => n + 1);
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }, []);

  const person = shown.state === "player" || shown.state === "staff" ? shown.value.person : null;
  const done = counts ? counts.matches + counts.mismatches : 0;

  return (
    <div className="verify-layout">
      <aside className="verify-side">
        <section className="card">
          <h2>Check against the game</h2>
          <p className="muted small">
            Look someone up here, open the same person in FM, and compare. Search by name, or by the ID FM shows next to
            the name on a profile.
          </p>
          <label className="visually-hidden" htmlFor="person-search">
            Name or ID
          </label>
          <input
            id="person-search"
            type="search"
            placeholder="Name or ID"
            value={text}
            autoFocus
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              const first = hits?.[0];
              if (e.key === "Enter" && first) setSelected({ uid: first.uid, staff: first.kind === "staff" });
            }}
          />
          <Progress done={done} counts={counts} />
          {hits && hits.length === 0 && <p className="muted">Nobody found{query.length < 2 ? " (type at least two letters)" : ""}.</p>}
          {hits && hits.length > 0 && (
            <ul className="hits">
              {hits.map((h) => (
                <li key={h.uid}>
                  <button
                    className={`hit${selected?.uid === h.uid ? " selected" : ""}`}
                    onClick={() => setSelected({ uid: h.uid, staff: h.kind === "staff" })}
                  >
                    <span className="hit-name">{h.name}</span>
                    <span className="muted small">
                      {h.kind === "staff" ? "staff" : "player"} · {h.age ?? "?"} · {h.club ?? "no club"}
                    </span>
                    {h.verification && <span className={`dot ${h.verification}`} title={`marked: ${h.verification}`} />}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        {checked.length > 0 && (
          <section className="card">
            <h2>Checked so far</h2>
            <ul className="hits">
              {checked.map((c) => (
                <li key={c.uid}>
                  <button className="hit" onClick={() => setSelected({ uid: c.uid, staff: c.kind === "staff" })}>
                    <span className="hit-name">{c.name ?? `ID ${c.uid}`}</span>
                    <span className="muted small">{c.mark.note ?? (c.name ? c.kind : "no longer in the scan")}</span>
                    <span className={`dot ${c.mark.result}`} title={c.mark.result} />
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}
      </aside>

      <div className="verify-main">
        {layout?.problem && (
          <section className="card problem" role="alert">
            <h2>Unverified fields cannot be marked</h2>
            <p>{layout.problem}</p>
          </section>
        )}
        {error && (
          <section className="card problem" role="alert">
            <p>{error}</p>
          </section>
        )}
        {shown.state === "none" && <p className="muted">Search for a person on the left.</p>}
        {shown.state === "loading" && <p className="muted">Loading…</p>}
        {shown.state === "missing" && (
          <section className="card">
            <p>
              Nobody with ID {shown.uid} is in the latest scan (or they are not a {selected?.staff ? "member of staff" : "player"}).
            </p>
          </section>
        )}
        {person && (
          <VerifyBar
            mark={person.verification}
            busy={busy}
            onMatch={() => act(() => api.verificationSet(person.uid, "match", null))}
            onMismatch={(note) => act(() => api.verificationSet(person.uid, "mismatch", note))}
            onClear={() => act(() => api.verificationClear(person.uid))}
          />
        )}
        {shown.state === "player" && <PlayerProfileView profile={shown.value} />}
        {shown.state === "staff" && <StaffProfileView profile={shown.value} />}
      </div>
    </div>
  );
}

function Progress({ done, counts }: { done: number; counts: VerificationCounts | null }) {
  return (
    <div className="progress" aria-live="polite">
      <progress value={Math.min(done, TARGET)} max={TARGET} aria-label="People checked" />
      <span className="small">
        {done} of {TARGET} checked
        {counts && done > 0 ? (
          <span className="muted">
            {" "}
            ({counts.matches} match, {counts.mismatches} {counts.mismatches === 1 ? "mismatch" : "mismatches"})
          </span>
        ) : null}
      </span>
    </div>
  );
}
