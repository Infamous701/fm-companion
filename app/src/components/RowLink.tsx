import type { KeyboardEvent, ReactNode } from "react";
import { stepRow, useRowNav, type Place } from "../lib/rowNav";

/** A link in a table cell: inline text (so a long name is still cut off with "…"), opened by a click or Enter. */
function CellLink({ onOpen, className, title, children }: { onOpen: () => void; className?: string; title?: string; children: ReactNode }) {
  return (
    <span
      role="link"
      tabIndex={0}
      className={`row-link${className ? ` ${className}` : ""}`}
      title={title}
      onClick={(e) => {
        e.stopPropagation();
        onOpen();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          onOpen();
        }
      }}
    >
      {children}
    </span>
  );
}

/** The row's name, opening its profile. Plain text where the table opens nothing. */
export function RowLink({ uid, className, children }: { uid: number; className?: string; children: ReactNode }) {
  const { openRow } = useRowNav();
  if (!openRow) return <span className={className}>{children}</span>;
  return (
    <CellLink className={`row-name-link${className ? ` ${className}` : ""}`} onOpen={() => openRow(uid)}>
      {children}
    </CellLink>
  );
}

/** A club or nation named in a row, opening it in the drawer. Plain text without an id or where nothing opens it. */
export function PlaceLink({ kind, uid, children }: { kind: Place["kind"]; uid: number | null | undefined; children: ReactNode }) {
  const { openPlace } = useRowNav();
  if (uid == null || !openPlace) return <>{children}</>;
  return (
    <CellLink title={kind === "club" ? "Open the club" : "Open the national teams"} onOpen={() => openPlace({ kind, uid })}>
      {children}
    </CellLink>
  );
}

/**
 * ↑ and ↓ in a table body move between the rows' name links (the keyboard's way through the list, now that a row
 * is not a button itself). For a `tbody`'s onKeyDown; leaves every other key alone.
 */
export function rowArrowKeys(e: KeyboardEvent<HTMLTableSectionElement>) {
  if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
  const row = (e.target as HTMLElement).closest("tr");
  if (!row) return;
  const rows = [...e.currentTarget.querySelectorAll<HTMLTableRowElement>("tr")].filter((r) => r.querySelector(".row-name-link"));
  const to = stepRow(rows.indexOf(row), rows.length, e.key);
  if (to === null) return;
  e.preventDefault();
  rows[to].querySelector<HTMLElement>(".row-name-link")?.focus();
}
