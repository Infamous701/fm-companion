import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Diagnostics } from "../bindings";
import { api } from "../lib/api";
import { bugReportUrl, copiedText } from "../lib/bugReport";
import { copyText } from "../lib/clipboard";
import { useApp } from "../lib/context";
import { GENDERS, GENDER_CODES } from "../lib/gender";
import { CURRENCY_OPTIONS, WAGE_PERIODS, WAGE_PERIOD_CODES, currencyHint } from "../lib/money";
import {
  SETTINGS_PAGES,
  SETTINGS_PAGE_NAMES,
  gameLine,
  loadSettingsPage,
  pageForKey,
  saveSettingsPage,
  versionLine,
  type SettingsPage,
} from "../lib/settingsPages";
import { radioGroupKeyDown } from "../lib/tabs";
import { updates } from "../lib/appUpdates";
import { loadAutoCheck, saveAutoCheck, statusText, useUpdateState } from "../lib/updates";
import type { ThemePrefs } from "../lib/theme";
import { AppearancePageIcon, CloseIcon, FemaleIcon, GeneralPageIcon, HelpPageIcon, MaleIcon, SupportIcon } from "./Icons";
import { Dropdown } from "./Dropdown";
import { Modal } from "./Modal";
import { PhotosCard } from "./PhotosCard";
import { ThemePicker } from "./ThemePicker";

const PAGE_ICONS: Record<SettingsPage, () => ReactNode> = {
  general: GeneralPageIcon,
  appearance: AppearancePageIcon,
  help: HelpPageIcon,
};

/**
 * One setting: its name and a short line saying what it does on the left, the control on the right. `detail`, the
 * longer explanation, is the text's tooltip.
 */
function Row({ title, hint, detail, children }: { title: string; hint: string; detail?: string; children: ReactNode }) {
  return (
    <div className="set-row">
      <div className="set-text" title={detail}>
        <div className="set-title">{title}</div>
        <div className="set-hint">{hint}</div>
      </div>
      <div className="set-control">{children}</div>
    </div>
  );
}

/** A group of rows on a page: a small heading over a panel, a line between its rows and none at its edges. */
function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="set-section" aria-label={title}>
      <h3>{title}</h3>
      <div className="set-group">{children}</div>
    </section>
  );
}

/** A plain fact in a group: its name on the left, its value on the right. */
function Fact({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="set-row">
      <div className="set-title">{title}</div>
      <div className="set-fact">{children}</div>
    </div>
  );
}

/** An on/off switch for a row. */
function Switch({ on, label, onChange }: { on: boolean; label: string; onChange: (on: boolean) => void }) {
  return (
    <button type="button" role="switch" aria-checked={on} aria-label={label} className="toggle-switch" onClick={() => onChange(!on)}>
      <span className="toggle-thumb" aria-hidden="true" />
    </button>
  );
}

/** General: whose records are shown, money, and the window. */
function GeneralPage() {
  const { money, setMoney, gender, setGender, confirmClose, setConfirmClose } = useApp();
  return (
    <>
      <Group title="Lists and profiles">
        <Row title="Gender" hint="Whose records lists and search show.">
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
        <Row
          title="Currency"
          hint={currencyHint(money.currency)}
          detail="Values, wages and balances are converted from the game's pounds at the game's own exchange rates."
        >
          <Dropdown
            label="Currency"
            showLabel={false}
            width="15rem"
            value={money.currency}
            options={CURRENCY_OPTIONS}
            onChange={(c) => setMoney({ ...money, currency: c })}
          />
        </Row>
        <Row title="Wages" hint="Per week, per month or per year.">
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
      </Group>
      <Group title="Window">
        <Row
          title="Ask before closing"
          hint="So a stray click does not shut the app."
          detail={'Ask "Close FM Companion?" when the window\'s X or Alt+F4 would close the app.'}
        >
          <Switch on={confirmClose} label="Ask before closing" onChange={setConfirmClose} />
        </Row>
      </Group>
    </>
  );
}

/** Appearance: the colour theme; the pictures beside names in the lists, and the graphics folder they come from. */
function AppearancePage({ theme, onTheme }: { theme: ThemePrefs; onTheme: (t: ThemePrefs) => void }) {
  const { listBadges, setListBadges, listPhotos, setListPhotos } = useApp();
  return (
    <>
      <Group title="Theme">
        <ThemePicker theme={theme} onChange={onTheme} />
      </Group>
      <Group title="Pictures">
        <Row
          title="Player & staff photos"
          hint="Show player and staff photos across profiles, lists, squads and search."
          detail="Show player and staff photos from your facepacks across the app. When off, initials are shown instead."
        >
          <Switch on={listPhotos} label="Player & staff photos" onChange={setListPhotos} />
        </Row>
        <Row
          title="Badges, logos & flags"
          hint="Show club badges, competition logos and nation flags across the app."
          detail="Show club badges, competition logos and nation flags from your logo packs across profiles, lists, squads and search."
        >
          <Switch on={listBadges} label="Badges, logos & flags" onChange={setListBadges} />
        </Row>
        <PhotosCard />
      </Group>
    </>
  );
}

/**
 * Updates: check now (or update, when a newer version was found), and whether to check when the app starts. The state
 * is shared with the banner over the screens (`lib/appUpdates.ts`).
 */
function UpdatesGroup() {
  const { state } = useUpdateState(updates);
  const [auto, setAuto] = useState(loadAutoCheck);
  const busy = state.kind === "checking" || state.kind === "installing";
  const offer = state.kind === "available" || (state.kind === "error" && state.info !== undefined);
  return (
    <Group title="Updates">
      <Row title="Check for updates" hint={statusText(state)}>
        {offer ? (
          <button type="button" className="btn" onClick={() => void updates.install()}>
            Update now
          </button>
        ) : (
          <button type="button" className="btn" disabled={busy} onClick={() => void updates.check()}>
            {state.kind === "checking" ? "Checking…" : "Check now"}
          </button>
        )}
      </Row>
      <Row title="Check when the app starts" hint="A quiet look at the website; nothing about you is sent.">
        <Switch
          on={auto}
          label="Check for updates when the app starts"
          onChange={(on) => {
            setAuto(on);
            saveAutoCheck(on);
          }}
        />
      </Row>
    </Group>
  );
}

/**
 * Help & About: report a bug on GitHub (the form opens with the versions filled in, and the diagnostics are copied to
 * paste into it), copy the diagnostics alone, open the log's folder, see exactly what would be copied; and the app's
 * and the game's versions, the credits and the licence (MIT), with the open-source licences folded away.
 */
function HelpPage({ diag }: { diag: Diagnostics | null }) {
  const [note, setNote] = useState<{ text: string; bad: boolean } | null>(null);
  const [supportErr, setSupportErr] = useState<string | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [notices, setNotices] = useState<string | null>(null);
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
    <>
      <Group title="Report a problem">
        <Row title="Report a bug" hint="Opens the bug form on GitHub and copies the diagnostics." detail="The form opens with the versions filled in; paste the diagnostics into it.">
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
        <Row
          title="Diagnostics"
          hint="Versions, the latest scan and recent log lines."
          detail="The app's and the game's versions, the latest scan and the last lines of the app's log, without your user name, your folders or your save's name."
        >
          <span className="set-buttons">
            <button type="button" className="btn" disabled={busy} onClick={() => run(async () => copiedText(false, (await copy()).copied))}>
              Copy
            </button>
            <button type="button" className="btn" disabled={busy} onClick={() => run(async () => (await api.openLogFolder(), "The log folder is open."))}>
              Open log folder
            </button>
          </span>
        </Row>
        <div className="set-row set-row-stack">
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
        </div>
      </Group>
      <p className={note?.bad ? "set-note bad" : "set-note"} role="status" aria-live="polite">
        {note?.text}
      </p>
      <UpdatesGroup />
      <Group title="About">
        <Fact title="FM Companion">{diag ? `Version ${diag.app_version}` : "…"}</Fact>
        <Fact title="Game">{diag ? gameLine(diag.game_version, diag.layout_exact) : "…"}</Fact>
        <Fact title="Credits">Game offsets from FMSuperScout (MIT) and tdg6661; role attributes after edgardavids8 on sortitoutsi.net.</Fact>
        <Fact title="Licence">Free and open source under the MIT licence. Not affiliated with Sports Interactive or SEGA.</Fact>
        <Row
          title="Support FM Companion"
          hint="Free and open source. Buy me a coffee on Ko-fi if it's helped your save."
          detail="Opens ko-fi.com/manosankardev in your browser. Every feature stays free and open source."
        >
          <button
            type="button"
            className="btn"
            onClick={async () => {
              setSupportErr(null);
              try {
                await api.openSupport();
              } catch (e) {
                setSupportErr(e instanceof Error ? e.message : String(e));
              }
            }}
          >
            <SupportIcon />
            Support on Ko-fi
          </button>
        </Row>
        <div className="set-row set-row-stack">
          <details
            className="set-diag"
            onToggle={(e) => {
              if ((e.currentTarget as HTMLDetailsElement).open && notices === null) {
                api.thirdPartyNotices().then(setNotices, (err) => setNotices(String(err)));
              }
            }}
          >
            <summary>Open-source licences</summary>
            <pre className="set-diag-text set-notices">{notices ?? "Reading…"}</pre>
          </details>
        </div>
      </Group>
      <p className="set-note bad" role="status" aria-live="polite">
        {supportErr}
      </p>
    </>
  );
}

/**
 * Every user setting, over the page, in three pages picked from a sidebar: General (gender, money, the window),
 * Appearance (theme; photos and badges in lists and the graphics folder) and Help & About. The page last open is
 * remembered. The sidebar is a vertical tab list: ↑ ↓ (or ← →), Home and End move between pages. Changes apply
 * immediately; Escape closes.
 */
export function SettingsDialog({ theme, onTheme, onClose }: { theme: ThemePrefs; onTheme: (t: ThemePrefs) => void; onClose: () => void }) {
  const [page, setPage] = useState<SettingsPage>(loadSettingsPage);
  const [diag, setDiag] = useState<Diagnostics | null>(null);
  const tabs = useRef<Partial<Record<SettingsPage, HTMLButtonElement | null>>>({});
  const body = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let live = true;
    api.diagnostics().then((d) => live && setDiag(d), () => {});
    return () => {
      live = false;
    };
  }, []);

  const open = (p: SettingsPage) => {
    setPage(p);
    saveSettingsPage(p);
    body.current?.scrollTo({ top: 0 });
  };

  return (
    <Modal onClose={onClose} ariaLabel="Settings" className="settings-modal">
      {(close) => (
        <>
          <div className="modal-bar">
            <h2>Settings</h2>
            <span className="spacer" />
            <div className="set-bar-actions">
              <button
                type="button"
                className="btn quiet set-bar-support"
                onClick={() => void api.openSupport().catch(() => {})}
                title="Support FM Companion on Ko-fi (ko-fi.com/manosankardev)"
              >
                <SupportIcon />
                Support on Ko-fi
              </button>
              <span className="set-bar-sep" aria-hidden="true" />
              <button className="btn quiet icon" onClick={close} aria-label="Close the settings" title="Esc to close">
                <CloseIcon />
              </button>
            </div>
          </div>
          <div className="set-layout">
            <nav className="set-nav">
              <div role="tablist" aria-orientation="vertical" aria-label="Settings pages" className="set-tabs">
                {SETTINGS_PAGES.map((p) => {
                  const Icon = PAGE_ICONS[p];
                  return (
                    <button
                      key={p}
                      ref={(el) => {
                        tabs.current[p] = el;
                      }}
                      type="button"
                      role="tab"
                      id={`set-tab-${p}`}
                      aria-selected={page === p}
                      aria-controls="set-page"
                      tabIndex={page === p ? 0 : -1}
                      className={page === p ? "set-tab on" : "set-tab"}
                      onClick={() => open(p)}
                      onKeyDown={(e) => {
                        const next = pageForKey(page, e.key);
                        if (!next) return;
                        e.preventDefault();
                        open(next);
                        tabs.current[next]?.focus();
                      }}
                    >
                      <Icon />
                      {SETTINGS_PAGE_NAMES[p]}
                    </button>
                  );
                })}
              </div>
              <div className="set-nav-foot">{diag ? versionLine(diag.app_version, diag.game_version) : ""}</div>
            </nav>
            <div className="set-page" id="set-page" role="tabpanel" aria-labelledby={`set-tab-${page}`} ref={body} tabIndex={-1}>
              {page === "general" && <GeneralPage />}
              {page === "appearance" && <AppearancePage theme={theme} onTheme={onTheme} />}
              {page === "help" && <HelpPage diag={diag} />}
            </div>
          </div>
        </>
      )}
    </Modal>
  );
}
