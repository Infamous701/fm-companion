import { useState } from "react";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";

/**
 * The banner for a save the scan cannot place: no single human manager has a club (the user is between jobs, or
 * the save has several human managers). One button per manager; a click remembers that manager and scans again.
 */
export function ManagerBanner({ text, managers, onRetry }: { text: string; managers: string[]; onRetry: () => void }) {
  const { t } = useTranslation();
  const [picking, setPicking] = useState<string | null>(null);
  const pick = (name: string) => {
    setPicking(name);
    api.scanAsManager(name).finally(() => setPicking(null));
  };
  return (
    <div className="banner warn" role="alert">
      <span className="banner-body">
        <span>
          <strong>{t("banners.manager.heading")}</strong> {text}
          {managers.length > 0 && ` ${t("banners.manager.pickHint")}`}
        </span>
      </span>
      <span className="banner-actions">
        {managers.map((name) => (
          <button key={name} type="button" className="btn" disabled={picking !== null} onClick={() => pick(name)}>
            {picking === name ? t("common.reading") : t("banners.manager.imManager", { name })}
          </button>
        ))}
        {managers.length === 0 && (
          <button type="button" className="btn" onClick={onRetry}>
            {t("common.retry")}
          </button>
        )}
      </span>
    </div>
  );
}
