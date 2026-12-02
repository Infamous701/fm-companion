import { useCallback, useEffect, useState } from "react";
import type { PhotosStatus } from "../bindings";
import { api } from "../lib/api";
import { describePhotos } from "../lib/photosStatus";
import { forgetPhotos } from "./PersonPhoto";
import { InfoTip } from "./parts";

/**
 * Where the pictures in profiles come from: the game's own graphics folder, found automatically or chosen
 * here. Shows what was found, and lets the user point the app at a different folder.
 */
export function PhotosCard() {
  const [status, setStatus] = useState<PhotosStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** Bumped after a change, to start asking for the status again. */
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    // The lookup takes a few seconds to build; ask again until it is ready.
    const poll = () =>
      api
        .photosStatus()
        .then((s) => {
          if (cancelled) return;
          setStatus(s);
          if (s.folder != null && s.mapped == null) timer = window.setTimeout(poll, 1000);
        })
        .catch((e: unknown) => !cancelled && setError(e instanceof Error ? e.message : String(e)));
    poll();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [reload]);

  const change = useCallback(async (to: () => Promise<string | null | undefined>) => {
    setBusy(true);
    setError(null);
    try {
      const path = await to();
      if (path === undefined) return; // cancelled in the chooser
      setStatus(await api.photosSetFolder(path));
      forgetPhotos();
      setReload((r) => r + 1);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }, []);

  if (!status) {
    return error ? (
      <section className="card problem" role="alert">
        <p>{error}</p>
        <button
          type="button"
          className="btn"
          onClick={() => {
            setError(null);
            setReload((r) => r + 1);
          }}
        >
          Retry
        </button>
      </section>
    ) : null;
  }
  const v = describePhotos(status);

  return (
    <section className="card photos-card">
      <p className={`photos-line ${v.tone}`} role={v.tone === "problem" ? "alert" : "status"}>
        <span className="photos-dot" aria-hidden="true" />
        <span>
          <strong>{v.headline}</strong>
          {v.detail ? <span className="muted"> · {v.detail}</span> : null}
        </span>
      </p>
      {v.folder && (
        <p className="muted">
          Pictures are read from <code>{v.folder}</code>{" "}
          <InfoTip text="This is the game's own graphics folder. The app only reads the pictures from it: it never copies, moves or changes them." />
        </p>
      )}
      <div className="photos-actions">
        <button className="btn" disabled={busy} onClick={() => change(async () => (await api.photosPickFolder()) ?? undefined)}>
          Choose folder…
        </button>
        {v.canUseAutomatic && (
          <button className="btn quiet" disabled={busy} onClick={() => change(async () => null)}>
            Use automatic
          </button>
        )}
      </div>
      {error && (
        <p className="notice-warn" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
