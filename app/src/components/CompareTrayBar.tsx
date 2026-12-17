import { useTranslation } from "../i18n";
import { MAX_COMPARE, MIN_COMPARE } from "../lib/compare";
import { useCompareTray } from "../lib/compareTray";
import { ListPhoto } from "./Badge";
import { CloseIcon, CompareIcon, TrashIcon } from "./Icons";

/**
 * The compare tray, shown in list count rows, the squad tab bar, and the full-page profile's top bar while people are
 * picked for a comparison: scales + count, mini avatar chips (a cross takes one out), Compare once there are two, and
 * a Clear icon button. Draws nothing while empty.
 */
export function CompareTrayBar() {
  const { t } = useTranslation("screens");
  const tray = useCompareTray();
  const n = tray.items.length;
  if (n === 0) return null;
  const noun = tray.items[0]?.kind === "staff" ? t("compareTray.staffNoun") : t("compareTray.playersNoun");
  return (
    <div className="cmp-tray" role="region" aria-label={t("compareTray.aria", { noun })}>
      <strong className="cmp-tray-count" title={t("compareTray.countTitle", { noun, n, max: MAX_COMPARE })}>
        <CompareIcon size={15} />
        <span>
          {n}/{MAX_COMPARE}
        </span>
      </strong>
      <ul className="cmp-tray-list">
        {tray.items.map((i) => (
          <li key={i.uid} className="cmp-tray-item">
            <ListPhoto uid={i.uid} name={i.name} />
            <span className="cmp-tray-name" title={i.name}>
              {i.name}
            </span>
            <button
              type="button"
              className="btn quiet icon"
              onClick={() => tray.remove(i.uid)}
              aria-label={t("compareTray.removeAria", { name: i.name })}
              title={t("compareTray.takeOut")}
            >
              <CloseIcon />
            </button>
          </li>
        ))}
      </ul>
      <button
        type="button"
        className="btn primary"
        disabled={n < MIN_COMPARE}
        onClick={() => tray.setOpen(true)}
        title={n < MIN_COMPARE ? t("compareTray.needMoreTitle") : t("compareTray.compareTitle")}
      >
        {t("compareTray.compare")}
      </button>
      <button
        type="button"
        className="btn quiet icon cmp-tray-clear"
        onClick={tray.clear}
        aria-label={t("compareTray.clearAria")}
        title={t("compareTray.clearAria")}
      >
        <TrashIcon />
      </button>
    </div>
  );
}
