import { useCallback, useEffect, useState } from "react";
import type { PhotosStatus } from "../bindings";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { describePhotos } from "../lib/photosStatus";
import { forgetPhotos } from "./PersonPhoto";
import { InfoTip } from "./parts";

/**
 * The Graphics folder setting: where the pictures come from (the game's own graphics folder, found automatically or chosen
 * here), in a read-only field with Choose folder beside it, and what was found under it.
 */
export function PhotosCard() {
  const { t } = useTranslation(["screens", "common"]);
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
      <div className="set-row set-row-stack" role="alert">
        <div className="set-title">{t("screens:photos.title")}</div>
        <p className="notice-warn">{error}</p>
        <button
          type="button"
          className="btn"
          onClick={() => {
            setError(null);
            setReload((r) => r + 1);
          }}
        >
          {t("screens:summary.retry")}
        </button>
      </div>
    ) : null;
  }
  const v = describePhotos(status);

  return (
    <div className="set-row set-row-stack">
      <div className="set-text">
        <label className="set-title photos-label" htmlFor="photos-folder">
          {t("screens:photos.title")} <InfoTip text={t("screens:photos.infoTip")} />
        </label>
        <div className="set-hint">{t("screens:photos.hint")}</div>
      </div>
      <div className="photos-folder-row">
        <input
          id="photos-folder"
          className="photos-path"
          type="text"
          readOnly
          value={v.folder ?? ""}
          placeholder={t("screens:photos.placeholder")}
          title={v.folder ?? undefined}
          spellCheck={false}
          onFocus={(e) => e.currentTarget.select()}
        />
        <button className="btn" disabled={busy} onClick={() => change(async () => (await api.photosPickFolder()) ?? undefined)}>
          {t("screens:photos.chooseFolder")}
        </button>
        {v.canUseAutomatic && (
          <button className="btn quiet" disabled={busy} onClick={() => change(async () => null)}>
            {t("screens:photos.useAutomatic")}
          </button>
        )}
      </div>
      <p className={`photos-line ${v.tone}`} role={v.tone === "problem" ? "alert" : "status"}>
        <span className="photos-dot" aria-hidden="true" />
        <span>
          <strong>{v.headline}</strong>
          {v.detail ? <span className="muted"> · {v.detail}</span> : null}
        </span>
      </p>
      {error && (
        <p className="notice-warn" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
