import { updates } from "../lib/appUpdates";
import { bannerShows, percent, useUpdateState } from "../lib/updates";

/**
 * The banner over the screens when a newer version is on the website: Update now (downloads, checks and installs it;
 * the app closes and the new version starts) or Later (hidden for that version until the app restarts; Settings > Help
 * & About still offers it). While installing it shows the download's progress; a failed install says why.
 */
export function UpdateBanner() {
  const { state, dismissed } = useUpdateState(updates);
  if (!bannerShows(state, dismissed)) return null;

  if (state.kind === "installing") {
    const pct = percent(state.progress);
    return (
      <div className="banner info" role="status" aria-live="polite">
        <span>
          <strong>Updating to version {state.info.version}.</strong>{" "}
          {pct === null ? "Downloading…" : `Downloading… ${pct}%`} The app will close and start again when it is installed.
        </span>
        {pct !== null && (
          <span className="update-meter" aria-hidden="true">
            <span style={{ width: `${pct}%` }} />
          </span>
        )}
      </div>
    );
  }

  if (state.kind === "error") {
    return (
      <div className="banner warn" role="alert">
        <span>
          <strong>The update could not be installed.</strong> Try again, or download it from the website.
        </span>
        <span className="banner-actions">
          <button type="button" className="btn quiet" onClick={() => updates.dismiss()}>
            Later
          </button>
          <button type="button" className="btn" onClick={() => void updates.install()}>
            Try again
          </button>
        </span>
      </div>
    );
  }

  if (state.kind !== "available") return null;
  return (
    <div className="banner info" role="status">
      <span>
        <strong>Version {state.info.version} is available.</strong> You have {state.info.current_version}. Updating takes a minute and
        keeps your data.
      </span>
      <span className="banner-actions">
        <button type="button" className="btn quiet" onClick={() => updates.dismiss()}>
          Later
        </button>
        <button type="button" className="btn" onClick={() => void updates.install()}>
          Update now
        </button>
      </span>
    </div>
  );
}
