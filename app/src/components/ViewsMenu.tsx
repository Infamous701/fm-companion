import { useState } from "react";
import type { Preset } from "../bindings";
import { useTranslation } from "../i18n";
import type { useSavedViews } from "../lib/useSavedViews";
import { CheckIcon, TrashIcon, ViewsIcon } from "./Icons";
import { Popover } from "./Popover";

/**
 * The saved views, as the contents of a popover: click one to apply it, save the table as it is under a name
 * (the same name replaces that view), delete a view after a second click that asks "Delete?".
 */
export function ViewsMenu({ views, activeId, error, onApply, onSave, onDelete }: {
  views: Preset[];
  /** The view the table is showing exactly, if any. */
  activeId: number | null;
  error: string | null;
  onApply: (view: Preset) => void;
  onSave: (name: string) => Promise<void>;
  onDelete: (id: number) => void;
}) {
  const { t } = useTranslation(["screens", "common"]);
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [confirm, setConfirm] = useState<number | null>(null);
  const trimmed = name.trim();
  const replaces = views.some((v) => v.name === trimmed);

  const save = async () => {
    if (!trimmed || saving) return;
    setSaving(true);
    try {
      await onSave(trimmed);
      setName("");
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <h3>{t("screens:viewsMenu.title")}</h3>
      {views.length === 0 ? (
        <p className="col-none">{t("screens:viewsMenu.empty")}</p>
      ) : (
        <ul className="view-list">
          {views.map((v, idx) => (
            <li key={v.id} className={v.id === activeId ? "view-row on" : "view-row"}>
              {confirm === v.id ? (
                <>
                  <span className="view-ask">{t("screens:viewsMenu.deleteAsk", { name: v.name })}</span>
                  <button type="button" className="btn bad" onClick={() => { onDelete(v.id); setConfirm(null); }}>
                    {t("common:common.delete")}
                  </button>
                  <button type="button" className="btn quiet" autoFocus onClick={() => setConfirm(null)}>
                    {t("screens:viewsMenu.keep")}
                  </button>
                </>
              ) : (
                <>
                  <button type="button" className="view-name" autoFocus={idx === 0} title={t("screens:viewsMenu.applyTitle")} onClick={() => onApply(v)}>
                    <span className="view-check">{v.id === activeId && <CheckIcon />}</span>
                    {v.name}
                    <span className="col-group">
                      {t("screens:viewsMenu.filterCount", { count: v.def.filters.length })}
                      {(v.def.columns ?? []).length > 0 && t("screens:viewsMenu.columnCount", { count: (v.def.columns ?? []).length })}
                    </span>
                  </button>
                  <button type="button" className="view-x" aria-label={t("screens:viewsMenu.deleteAria", { name: v.name })} title={t("screens:viewsMenu.deleteTitle")} onClick={() => setConfirm(v.id)}>
                    <TrashIcon />
                  </button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      <h4 className="col-section">{t("screens:viewsMenu.saveHeading")}</h4>
      <form
        className="view-save"
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <input
          className="col-search"
          autoFocus={views.length === 0}
          placeholder={t("screens:viewsMenu.namePlaceholder")}
          aria-label={t("screens:viewsMenu.nameAria")}
          maxLength={60}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button className="btn" type="submit" disabled={!trimmed || saving} title={replaces ? t("screens:viewsMenu.replaceTitle") : t("screens:viewsMenu.saveTitle")}>
          {replaces ? t("screens:viewsMenu.replace") : t("common:common.save")}
        </button>
      </form>
      {error && <p className="field-error" role="alert">{error}</p>}
    </>
  );
}

/** The Views button of a list table and its menu (`views` from `useSavedViews`). */
export function ViewsButton({ views }: { views: ReturnType<typeof useSavedViews> }) {
  const { t } = useTranslation("screens");
  return (
    <span className="anchor">
      <button type="button" className="btn quiet" onClick={() => views.setOpen((o) => !o)} aria-expanded={views.open}>
        <ViewsIcon /> {t("viewsMenu.title")}
      </button>
      {views.open && (
        <Popover align="right" label={t("viewsMenu.title")} onClose={() => views.setOpen(false)}>
          <ViewsMenu
            views={views.views}
            activeId={views.activeId}
            error={views.error}
            onApply={views.applyView}
            onSave={views.save}
            onDelete={views.remove}
          />
        </Popover>
      )}
    </span>
  );
}
