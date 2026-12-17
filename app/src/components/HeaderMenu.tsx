import { useState } from "react";
import { useTranslation } from "../i18n";
import { PINNED } from "../lib/columns";
import type { MenuField } from "../lib/columnMenu";
import { ColumnPicker } from "./ColumnPicker";
import { ContextMenu } from "./ContextMenu";
import { AddItemIcon, HideItemIcon, ResetItemIcon } from "./Icons";
import type { HeaderMenuAt } from "./TableHead";

/**
 * The menu a right-click on a column heading opens: add a column straight after it (then a picker of the fields
 * not shown yet), hide it (not Name), or reset the columns.
 */
export function HeaderMenu({
  at,
  notShown,
  names,
  labelOf,
  onAddAfter,
  onHide,
  onReset,
  onClose,
}: {
  at: HeaderMenuAt;
  notShown: MenuField[];
  names: ReadonlyMap<string, string>;
  labelOf: (key: string) => string | undefined;
  onAddAfter: (key: string, afterKey: string) => void;
  onHide: (key: string) => void;
  onReset: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation("screens");
  const [picking, setPicking] = useState(false);
  return (
    <ContextMenu
      x={at.x}
      y={at.y}
      label={picking ? t("headerMenu.addColumnLabel") : t("headerMenu.columnLabel")}
      role={picking ? "dialog" : "menu"}
      onEscape={
        picking
          ? () => {
              setPicking(false);
              return true;
            }
          : undefined
      }
      onClose={onClose}
    >
      {!picking ? (
        <>
          <button type="button" className="ctx-item" role="menuitem" autoFocus onClick={() => setPicking(true)}>
            <span className="ctx-lead">
              <AddItemIcon />
            </span>
            {t("headerMenu.addColumn")}
          </button>
          {!at.filler && at.key !== PINNED && (
            <button
              type="button"
              className="ctx-item"
              role="menuitem"
              onClick={() => {
                onHide(at.key);
                onClose();
              }}
            >
              <span className="ctx-lead">
                <HideItemIcon />
              </span>
              {t("headerMenu.hideColumn")}
            </button>
          )}
          <div className="ctx-sep" role="separator" />
          <button
            type="button"
            className="ctx-item"
            role="menuitem"
            title={t("headerMenu.resetTitle")}
            onClick={() => {
              onReset();
              onClose();
            }}
          >
            <span className="ctx-lead">
              <ResetItemIcon />
            </span>
            {t("headerMenu.resetColumns")}
          </button>
        </>
      ) : (
        <ColumnPicker
          fields={notShown}
          names={names}
          after={labelOf(at.key)}
          onPick={(key) => {
            onAddAfter(key, at.key);
            onClose();
          }}
        />
      )}
    </ContextMenu>
  );
}
