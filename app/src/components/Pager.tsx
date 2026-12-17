import { useState } from "react";
import { useTranslation } from "../i18n";
import { formatNumber } from "../lib/format";
import { clampPage, pageWindow } from "../lib/paging";
import { PageFirstIcon, PageLastIcon, PageNextIcon, PagePrevIcon } from "./Icons";

/**
 * The footer of the players table: what is shown, the page buttons and a box to jump to a page. `page` is 0-based. Keys: `[` and `]` for the previous and next page, Ctrl+Home
 * and Ctrl+End for the first and last (handled by the screen).
 */
export function Pager({ page, pages, total, size, busy, onPage }: {
  page: number;
  pages: number;
  total: number;
  /** Rows per page. */
  size: number;
  /** A page is loading: the buttons wait, so a quick double click cannot skip one. */
  busy: boolean;
  onPage: (page: number) => void;
}) {
  const { t } = useTranslation("screens");
  const [jump, setJump] = useState("");
  if (total === 0 && busy) return null;
  const first = total === 0 ? 0 : page * size + 1;
  const last = Math.min(total, (page + 1) * size);

  const go = () => {
    const n = Number(jump.trim());
    setJump("");
    if (jump.trim() !== "" && Number.isFinite(n)) onPage(clampPage(n - 1, pages));
  };

  return (
    <div className="pager">
      <span className="muted pager-status">
        {t("pager.range", { first: formatNumber(first), last: formatNumber(last), total: formatNumber(total) })}
      </span>
      <span className="spacer" />
      <nav className="pager-pages" aria-label={t("pager.pagesAria")}>
        <button className="btn quiet icon" onClick={() => onPage(0)} disabled={busy || page === 0} aria-label={t("pager.firstPage")} title={t("pager.firstPageTitle")}>
          <PageFirstIcon />
        </button>
        <button className="btn quiet icon" onClick={() => onPage(page - 1)} disabled={busy || page === 0} aria-label={t("pager.prevPage")} title={t("pager.prevPageTitle")}>
          <PagePrevIcon />
        </button>
        {pageWindow(page, pages).map((p, i) =>
          p === "gap" ? (
            <span key={`gap${i}`} className="pg-gap" aria-hidden="true">
              …
            </span>
          ) : (
            <button
              key={p}
              className={p === page ? "pg current" : "pg"}
              aria-current={p === page ? "page" : undefined}
              disabled={busy && p !== page}
              onClick={() => onPage(p)}
            >
              {formatNumber(p + 1)}
            </button>
          ),
        )}
        <button className="btn quiet icon" onClick={() => onPage(page + 1)} disabled={busy || page + 1 >= pages} aria-label={t("pager.nextPage")} title={t("pager.nextPageTitle")}>
          <PageNextIcon />
        </button>
        <button className="btn quiet icon" onClick={() => onPage(pages - 1)} disabled={busy || page + 1 >= pages} aria-label={t("pager.lastPage")} title={t("pager.lastPageTitle")}>
          <PageLastIcon />
        </button>
      </nav>
      <span className="spacer" />
      <label className="pager-field">
        <span className="muted">{t("pager.goTo")}</span>
        <input
          className="pager-jump"
          inputMode="numeric"
          aria-label={t("pager.goToAria")}
          placeholder={`1–${formatNumber(pages)}`}
          disabled={busy || pages <= 1}
          value={jump}
          onChange={(e) => setJump(e.target.value.replace(/[^0-9]/g, ""))}
          onKeyDown={(e) => e.key === "Enter" && go()}
          onBlur={() => setJump("")}
        />
      </label>
    </div>
  );
}
