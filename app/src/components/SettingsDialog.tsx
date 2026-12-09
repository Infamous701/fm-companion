import { useState, type ReactNode } from "react";
import { api } from "../lib/api";
import { bugReportUrl, copiedText } from "../lib/bugReport";
import { copyText } from "../lib/clipboard";
import { useApp } from "../lib/context";
import { GENDERS, GENDER_CODES } from "../lib/gender";
import { CURRENCIES, CURRENCY_CODES, WAGE_PERIODS, WAGE_PERIOD_CODES } from "../lib/money";
import { radioGroupKeyDown } from "../lib/tabs";
import type { ThemePrefs } from "../lib/theme";
import { CloseIcon, FemaleIcon, MaleIcon } from "./Icons";
import { Modal } from "./Modal";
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
 * Help: report a bug on GitHub (the form opens with the versions filled in, and the diagnostics are copied to paste
 * into it), copy the diagnostics alone, open the log's folder, and see exactly what would be copied.
 */
function HelpSection() {
  const [note, setNote] = useState<{ text: string; bad: boolean } | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const run = async (f: () => Promise<string>) => {
    setBusy(true);
    try {
      setNote({ text: await f(), bad: false });
    } catch (e) {
      setNote({ text: e instanceof Error ? e.message : String(e), bad: true });
    } finally {
      setBusy(false);
    }
  };
  const copy = async () => {
    const d = await api.diagnostics();
    setPreview(d.text);
    return { d, copied: await copyText(d.text) };
  };
  return (
    <section className="set-section" aria-label="Help">
      <h3>Help</h3>
      <Row title="Report a bug" hint="Opens the bug form on GitHub with the versions filled in, and copies the diagnostics for you to paste into it.">
        <button
          type="button"
          className="btn"
          disabled={busy}
          onClick={() =>
            run(async () => {
              const { d, copied } = await copy();
              await api.openIssues(bugReportUrl(d.app_version, d.game_version, d.layout_exact));
              return copiedText(true, copied);
            })
          }
        >
          Report a bug
        </button>
      </Row>
      <Row title="Copy diagnostics" hint="The app's and the game's versions, the latest scan and the last lines of the app's log, without your user name, your folders or your save's name.">
        <button type="button" className="btn" disabled={busy} onClick={() => run(async () => copiedText(false, (await copy()).copied))}>
          Copy
        </button>
      </Row>
      <Row title="Log folder" hint="Where the app keeps app.log, the record of its starts, scans and closes.">
        <button type="button" className="btn" disabled={busy} onClick={() => run(async () => (await api.openLogFolder(), "The log folder is open."))}>
          Open folder
        </button>
      </Row>
      <p className={note?.bad ? "set-note bad" : "set-note"} role="status" aria-live="polite">
        {note?.text}
      </p>
      <details
        className="set-diag"
        onToggle={(e) => {
          if ((e.currentTarget as HTMLDetailsElement).open && preview === null) {
            api.diagnostics().then((d) => setPreview(d.text), (err) => setPreview(String(err)));
          }
        }}
      >
        <summary>What is copied</summary>
        <pre className="set-diag-text">{preview ?? "Reading…"}</pre>
      </details>
    </section>
  );
}

/**
 * Every user setting in one place, over the page: the colour theme, how money and people are shown, and where
 * the pictures come from. Changes apply immediately.
 */
export function SettingsDialog({ theme, onTheme, onClose }: { theme: ThemePrefs; onTheme: (t: ThemePrefs) => void; onClose: () => void }) {
  const { money, setMoney, gender, setGender, listBadges, setListBadges, listPhotos, setListPhotos, confirmClose, setConfirmClose } = useApp();

  return (
    <Modal onClose={onClose} ariaLabel="Settings">
      {(close) => (
        <>
          <div className="modal-bar">
            <h2>Settings</h2>
            <span className="spacer" />
            <button className="btn quiet icon" onClick={close} aria-label="Close the settings" title="Esc to close">
              <CloseIcon />
            </button>
          </div>
          <div className="modal-body">
          <section className="set-section" aria-label="Appearance">
            <h3>Appearance</h3>
            <ThemePicker theme={theme} onChange={onTheme} />
          </section>

          <section className="set-section" aria-label="Lists and profiles">
            <h3>Lists and profiles</h3>
            <Row title="Gender" hint="Whose records every list and search shows.">
              <span className="seg set-seg" role="radiogroup" aria-label="Gender" onKeyDown={radioGroupKeyDown}>
                {GENDER_CODES.map((g) => (
                  <button
                    key={g}
                    type="button"
                    role="radio"
                    aria-checked={gender === g}
                    tabIndex={gender === g ? 0 : -1}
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
            <Row title="Currency" hint="Values, wages and balances are converted from the game's pounds.">
              <span className="seg set-seg" role="radiogroup" aria-label="Currency" onKeyDown={radioGroupKeyDown}>
                {CURRENCY_CODES.map((c) => (
                  <button
                    key={c}
                    type="button"
                    role="radio"
                    aria-checked={money.currency === c}
                    tabIndex={money.currency === c ? 0 : -1}
                    className={money.currency === c ? "on" : undefined}
                    title={c === "GBP" ? "Game's native currency" : `Converted at £1 = ${CURRENCIES[c].symbol}${money.rates[c]}`}
                    onClick={() => setMoney({ ...money, currency: c })}
                  >
                    {CURRENCIES[c].symbol} {c}
                  </button>
                ))}
              </span>
            </Row>
            <Row title="Wages" hint="Whether wages are shown per week, per month or per year.">
              <span className="seg set-seg" role="radiogroup" aria-label="Wages" onKeyDown={radioGroupKeyDown}>
                {WAGE_PERIOD_CODES.map((p) => (
                  <button
                    key={p}
                    type="button"
                    role="radio"
                    aria-checked={money.period === p}
                    tabIndex={money.period === p ? 0 : -1}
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

          <section className="set-section" aria-label="Window">
            <h3>Window</h3>
            <Row title="Ask before closing" hint="Ask &quot;Close FM Companion?&quot; when the window's X or Alt+F4 would close the app, so a stray click does not shut it.">
              <button
                type="button"
                role="switch"
                aria-checked={confirmClose}
                aria-label="Ask before closing"
                className="toggle-switch"
                onClick={() => setConfirmClose(!confirmClose)}
              >
                <span className="toggle-thumb" aria-hidden="true" />
              </button>
            </Row>
          </section>

          <HelpSection />
          </div>
        </>
      )}
    </Modal>
  );
}
