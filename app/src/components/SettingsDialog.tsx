import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useApp } from "../lib/context";
import { GENDERS, GENDER_CODES } from "../lib/gender";
import { CURRENCIES, CURRENCY_CODES, WAGE_PERIODS, WAGE_PERIOD_CODES } from "../lib/money";
import type { Theme } from "../lib/theme";
import { Dropdown } from "./Dropdown";
import { CloseIcon } from "./Icons";
import { PhotosCard } from "./PhotosCard";
import { ThemePicker } from "./ThemePicker";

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
 * Every user setting in one place, over the page: the colour theme, how money and people are shown, and where
 * the pictures come from. Changes apply as soon as they are made (there is nothing to save). Escape, the close
 * button or a click outside closes it.
 */
export function SettingsDialog({ theme, onTheme, onClose }: { theme: Theme; onTheme: (t: Theme) => void; onClose: () => void }) {
  const { money, setMoney, gender, setGender, listBadges, setListBadges, listPhotos, setListPhotos } = useApp();
  const root = useRef<HTMLDivElement>(null);

  // Escape closes (a dropdown that is open closes first: it handles Escape itself and stops it here), and the
  // dialog takes the keyboard so it does not stay on the page behind
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.defaultPrevented) onClose();
    };
    document.addEventListener("keydown", key);
    root.current?.focus();
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  // drawn straight into the page body: the top bar it is opened from has its own layer, which would trap a fixed box
  return createPortal(
    <>
      <div className="modal-backdrop" onClick={onClose} />
      <div className="modal" role="dialog" aria-modal="true" aria-label="Settings" ref={root} tabIndex={-1}>
        <div className="modal-bar">
          <h2>Settings</h2>
          <span className="spacer" />
          <button className="btn quiet icon" onClick={onClose} aria-label="Close the settings" title="Esc to close">
            <CloseIcon />
          </button>
        </div>
        <div className="modal-body">
          <section className="set-section" aria-label="Appearance">
            <h3>Appearance</h3>
            <Row title="Theme" hint="The colours of the app. “System” follows your device’s light or dark setting.">
              <ThemePicker theme={theme} onChange={onTheme} showLabel={false} />
            </Row>
          </section>

          <section className="set-section" aria-label="Lists and profiles">
            <h3>Lists and profiles</h3>
            <Row title="Gender" hint="Whose records every list and search shows.">
              <Dropdown
                label="Gender"
                showLabel={false}
                width="8rem"
                value={gender}
                options={GENDER_CODES.map((g) => ({ value: g, label: GENDERS[g] }))}
                onChange={setGender}
              />
            </Row>
            <Row title="Currency" hint="Values, wages and balances are converted from the game’s pounds.">
              <Dropdown
                label="Currency"
                showLabel={false}
                width="8rem"
                value={money.currency}
                options={CURRENCY_CODES.map((c) => ({ value: c, label: `${CURRENCIES[c].symbol} ${c}` }))}
                onChange={(currency) => setMoney({ ...money, currency })}
              />
            </Row>
            <Row title="Wages" hint="Whether wages are shown per week, per month or per year.">
              <Dropdown
                label="Wages"
                showLabel={false}
                width="8rem"
                value={money.period}
                options={WAGE_PERIOD_CODES.map((p) => ({ value: p, label: WAGE_PERIODS[p].name }))}
                onChange={(period) => setMoney({ ...money, period })}
              />
            </Row>
          </section>

          <section className="set-section" aria-label="Pictures">
            <h3>Pictures</h3>
            <Row title="Photos in lists" hint="Small round photos of players and staff in the lists, squads and search, from the game's graphics folder.">
              <Dropdown
                label="Photos in lists"
                showLabel={false}
                width="8rem"
                value={listPhotos ? "on" : "off"}
                options={[
                  { value: "on", label: "Show" },
                  { value: "off", label: "Hide" },
                ]}
                onChange={(v) => setListPhotos(v === "on")}
              />
            </Row>
            <Row title="Badges in lists" hint="Club badges, flags and league logos beside the names in the lists and the search, from your logo packs.">
              <Dropdown
                label="Badges in lists"
                showLabel={false}
                width="8rem"
                value={listBadges ? "on" : "off"}
                options={[
                  { value: "on", label: "Show" },
                  { value: "off", label: "Hide" },
                ]}
                onChange={(v) => setListBadges(v === "on")}
              />
            </Row>
            <PhotosCard />
          </section>
        </div>
      </div>
    </>,
    document.body,
  );
}
