import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useApp } from "../lib/context";
import { GENDERS, GENDER_CODES } from "../lib/gender";
import { CURRENCIES, CURRENCY_CODES, WAGE_PERIODS, WAGE_PERIOD_CODES } from "../lib/money";
import { tabForKey } from "../lib/tabs";
import type { Theme } from "../lib/theme";
import { TIPS } from "../lib/tips";
import { CloseIcon, FemaleIcon, MaleIcon } from "./Icons";
import { PhotosCard } from "./PhotosCard";
import { ThemePicker } from "./ThemePicker";

const MODAL_TABS = ["general", "tips"] as const;
type ModalTab = (typeof MODAL_TABS)[number];

const SHORTCUTS: { keys: string[]; label: string }[] = [
  { keys: ["/", "Ctrl+K"], label: "Focus search (names, #ID, or filters)" },
  { keys: ["Alt+1", "Alt+6"], label: "Switch screens (Players to Database)" },
  { keys: ["Ctrl+,"], label: "Open Settings" },
  { keys: ["[", "]"], label: "Previous / next table page" },
  { keys: ["Ctrl+Home", "Ctrl+End"], label: "First / last table page" },
  { keys: ["↑", "↓"], label: "Previous / next profile (drawer open)" },
  { keys: ["S"], label: "Shortlist person (profile open)" },
  { keys: ["Esc"], label: "Close drawer, dialog, or clear search" },
];

/** One setting: its name and a line saying what it does on the left, the control on the right. */
function Row({ title, hint, children }: { title: string; hint: string; children: ReactNode }) {
  return (
    <div className="set-row">
      <div className="set-text">
        <div className="set-title">{title}</div>
        <div className="set-hint">{hint}</div>
      </div>
      <div className="set-control">{children}</div>
    </div>
  );
}

/**
 * Every user setting in one place, over the page: the colour theme, how money and people are shown, where
 * the pictures come from, and a Tips & Shortcuts reference. Changes apply immediately.
 */
export function SettingsDialog({ theme, onTheme, onClose }: { theme: Theme; onTheme: (t: Theme) => void; onClose: () => void }) {
  const { money, setMoney, gender, setGender, listBadges, setListBadges, listPhotos, setListPhotos } = useApp();
  const [tab, setTab] = useState<ModalTab>("general");
  const [tipQuery, setTipQuery] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const tabRefs = useRef<Partial<Record<ModalTab, HTMLButtonElement | null>>>({});

  const filteredTips = useMemo(() => {
    const q = tipQuery.trim().toLowerCase();
    if (!q) return TIPS;
    return TIPS.filter((t) => t.text.toLowerCase().includes(q));
  }, [tipQuery]);

  // Escape closes (a dropdown that is open closes first: it handles Escape itself and stops it here), and the
  // dialog takes the keyboard so it does not stay on the page behind
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.defaultPrevented) onClose();
    };
    document.addEventListener("keydown", key);
    root.current?.focus();
    return () => {
      document.removeEventListener("keydown", key);
      prev?.focus?.();
    };
  }, [onClose]);

  // drawn straight into the page body: the top bar it is opened from has its own layer, which would trap a fixed box
  return createPortal(
    <>
      <div className="modal-backdrop" onClick={onClose} />
      <div className="modal" role="dialog" aria-modal="true" aria-label="Settings" ref={root} tabIndex={-1}>
        <div className="modal-bar">
          <h2>Settings</h2>
          <div className="card-tabs modal-tabs" role="tablist" aria-label="Settings sections">
            {MODAL_TABS.map((t) => {
              const on = t === tab;
              return (
                <button
                  key={t}
                  ref={(el) => {
                    tabRefs.current[t] = el;
                  }}
                  type="button"
                  role="tab"
                  aria-selected={on}
                  tabIndex={on ? 0 : -1}
                  className={on ? "on" : undefined}
                  onClick={() => setTab(t)}
                  onKeyDown={(e) => {
                    const next = tabForKey(MODAL_TABS, t, e.key);
                    if (next) {
                      e.preventDefault();
                      setTab(next);
                      tabRefs.current[next]?.focus();
                    }
                  }}
                >
                  {t === "general" ? "General" : "Tips & Shortcuts"}
                </button>
              );
            })}
          </div>
          <span className="spacer" />
          <button className="btn quiet icon" onClick={onClose} aria-label="Close the settings" title="Esc to close">
            <CloseIcon />
          </button>
        </div>
        <div className="modal-body">
          {tab === "general" ? (
            <>
              <section className="set-section" aria-label="Appearance">
                <h3>Appearance</h3>
                <Row title="Theme" hint="The colours of the app. “System” follows your device’s light or dark setting.">
                  <ThemePicker theme={theme} onChange={onTheme} showLabel={false} />
                </Row>
              </section>

              <section className="set-section" aria-label="Lists and profiles">
                <h3>Lists and profiles</h3>
                <Row title="Gender" hint="Whose records every list and search shows.">
                  <span className="seg set-seg" role="radiogroup" aria-label="Gender">
                    {GENDER_CODES.map((g) => (
                      <button
                        key={g}
                        type="button"
                        role="radio"
                        aria-checked={gender === g}
                        className={gender === g ? "on" : undefined}
                        onClick={() => setGender(g)}
                      >
                        {g === "male" && <MaleIcon />}
                        {g === "female" && <FemaleIcon />}
                        {g === "both" && (
                          <span className="seg-pair" aria-hidden="true">
                            <MaleIcon />
                            <FemaleIcon />
                          </span>
                        )}
                        {GENDERS[g]}
                      </button>
                    ))}
                  </span>
                </Row>
                <Row title="Currency" hint="Values, wages and balances are converted from the game’s pounds.">
                  <span className="seg set-seg" role="radiogroup" aria-label="Currency">
                    {CURRENCY_CODES.map((c) => (
                      <button
                        key={c}
                        type="button"
                        role="radio"
                        aria-checked={money.currency === c}
                        className={money.currency === c ? "on" : undefined}
                        onClick={() => setMoney({ ...money, currency: c })}
                      >
                        {CURRENCIES[c].symbol} {c}
                      </button>
                    ))}
                  </span>
                </Row>
                <Row title="Wages" hint="Whether wages are shown per week, per month or per year.">
                  <span className="seg set-seg" role="radiogroup" aria-label="Wages">
                    {WAGE_PERIOD_CODES.map((p) => (
                      <button
                        key={p}
                        type="button"
                        role="radio"
                        aria-checked={money.period === p}
                        className={money.period === p ? "on" : undefined}
                        onClick={() => setMoney({ ...money, period: p })}
                      >
                        {WAGE_PERIODS[p].name}
                      </button>
                    ))}
                  </span>
                </Row>
              </section>

              <section className="set-section" aria-label="Pictures">
                <h3>Pictures</h3>
                <Row title="Photos in lists" hint="Small round photos of players and staff in the lists, squads and search, from the game's graphics folder.">
                  <button
                    type="button"
                    role="switch"
                    aria-checked={listPhotos}
                    aria-label="Photos in lists"
                    className="toggle-switch"
                    onClick={() => setListPhotos(!listPhotos)}
                  >
                    <span className="toggle-thumb" aria-hidden="true" />
                  </button>
                </Row>
                <Row title="Badges in lists" hint="Club badges, flags and league logos beside the names in the lists and the search, from your logo packs.">
                  <button
                    type="button"
                    role="switch"
                    aria-checked={listBadges}
                    aria-label="Badges in lists"
                    className="toggle-switch"
                    onClick={() => setListBadges(!listBadges)}
                  >
                    <span className="toggle-thumb" aria-hidden="true" />
                  </button>
                </Row>
                <PhotosCard />
              </section>
            </>
          ) : (
            <>
              <section className="set-section" aria-label="Keyboard shortcuts">
                <h3>Keyboard shortcuts</h3>
                <dl className="shortcuts-grid">
                  {SHORTCUTS.map((s) => (
                    <div key={s.label} className="shortcut-item">
                      <dt>
                        {s.keys.map((k, i) => (
                          <span key={k}>
                            {i > 0 && <span className="muted"> / </span>}
                            <kbd className="kbd">{k}</kbd>
                          </span>
                        ))}
                      </dt>
                      <dd>{s.label}</dd>
                    </div>
                  ))}
                </dl>
              </section>

              <section className="set-section" aria-label="Tips">
                <div className="tips-head">
                  <h3>
                    Tips{" "}
                    <span className="muted">
                      ({filteredTips.length}
                      {tipQuery.trim() ? ` of ${TIPS.length}` : ""})
                    </span>
                  </h3>
                  <input
                    type="search"
                    className="tips-search"
                    placeholder="Filter tips…"
                    aria-label="Filter tips"
                    value={tipQuery}
                    onChange={(e) => setTipQuery(e.target.value)}
                  />
                </div>
                {filteredTips.length === 0 ? (
                  <p className="muted small">No tips match “{tipQuery.trim()}”.</p>
                ) : (
                  <ul className="tips-list">
                    {filteredTips.map((t) => (
                      <li key={t.id}>{t.text}</li>
                    ))}
                  </ul>
                )}
              </section>
            </>
          )}
        </div>
      </div>
    </>,
    document.body,
  );
}
