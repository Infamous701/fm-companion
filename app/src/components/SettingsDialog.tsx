import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Diagnostics } from "../bindings";
import { api } from "../lib/api";
import { bugReportUrl, copiedText } from "../lib/bugReport";
import { copyText } from "../lib/clipboard";
import { useApp } from "../lib/context";
import { LANGUAGE_OPTIONS, useTranslation } from "../i18n";
import { GENDERS, GENDER_CODES } from "../lib/gender";
import { currencyOptions, WAGE_PERIOD_CODES, currencyHint, wagePeriodName } from "../lib/money";
import {
  SETTINGS_PAGES,
  gameLine,
  loadSettingsPage,
  pageForKey,
  saveSettingsPage,
  settingsPageName,
  versionLine,
  type SettingsPage,
} from "../lib/settingsPages";
import { radioGroupKeyDown } from "../lib/tabs";
import { updates } from "../lib/appUpdates";
import { loadAutoCheck, parseReleaseNotes, saveAutoCheck, statusText, useUpdateState } from "../lib/updates";
import { ReleaseNotesModal } from "./ReleaseNotesModal";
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
  const { t } = useTranslation();
  const { language, setLanguage, money, setMoney, gender, setGender, confirmClose, setConfirmClose } = useApp();
  return (
    <>
      <Group title={t("settings.general.listsAndProfiles")}>
        <Row title={t("settings.general.language")} hint={t("settings.general.languageHint")}>
          <Dropdown
            label={t("settings.general.language")}
            showLabel={false}
            width="15rem"
            value={language}
            options={LANGUAGE_OPTIONS}
            onChange={setLanguage}
          />
        </Row>
        <Row title={t("settings.general.gender")} hint={t("settings.general.genderHint")}>
          <span className="seg set-seg" role="radiogroup" aria-label={t("settings.general.gender")} onKeyDown={radioGroupKeyDown}>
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
                {t(`gender.${g}`, { defaultValue: GENDERS[g] })}
              </button>
            ))}
          </span>
        </Row>
        <Row
          title={t("settings.general.currency")}
          hint={currencyHint(money.currency)}
          detail={t("settings.general.currencyDetail")}
        >
          <Dropdown
            label={t("settings.general.currency")}
            showLabel={false}
            width="15rem"
            value={money.currency}
            options={currencyOptions()}
            onChange={(c) => setMoney({ ...money, currency: c })}
          />
        </Row>
        <Row title={t("settings.general.wages")} hint={t("settings.general.wagesHint")}>
          <span className="seg set-seg" role="radiogroup" aria-label={t("settings.general.wages")} onKeyDown={radioGroupKeyDown}>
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
                {wagePeriodName(p)}
              </button>
            ))}
          </span>
        </Row>
      </Group>
      <Group title={t("settings.general.window")}>
        <Row
          title={t("settings.general.confirmClose")}
          hint={t("settings.general.confirmCloseHint")}
          detail={t("settings.general.confirmCloseDetail")}
        >
          <Switch on={confirmClose} label={t("settings.general.confirmClose")} onChange={setConfirmClose} />
        </Row>
      </Group>
    </>
  );
}

/** Appearance: the colour theme; the pictures beside names in the lists, and the graphics folder they come from. */
function AppearancePage({ theme, onTheme }: { theme: ThemePrefs; onTheme: (t: ThemePrefs) => void }) {
  const { t } = useTranslation();
  const { listBadges, setListBadges, listPhotos, setListPhotos } = useApp();
  return (
    <>
      <Group title={t("settings.appearance.theme")}>
        <ThemePicker theme={theme} onChange={onTheme} />
      </Group>
      <Group title={t("settings.appearance.pictures")}>
        <Row
          title={t("settings.appearance.photos")}
          hint={t("settings.appearance.photosHint")}
          detail={t("settings.appearance.photosDetail")}
        >
          <Switch on={listPhotos} label={t("settings.appearance.photos")} onChange={setListPhotos} />
        </Row>
        <Row
          title={t("settings.appearance.badges")}
          hint={t("settings.appearance.badgesHint")}
          detail={t("settings.appearance.badgesDetail")}
        >
          <Switch on={listBadges} label={t("settings.appearance.badges")} onChange={setListBadges} />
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
  const { t } = useTranslation();
  const { state } = useUpdateState(updates);
  const [auto, setAuto] = useState(loadAutoCheck);
  const [notesOpen, setNotesOpen] = useState(false);
  const busy = state.kind === "checking" || state.kind === "installing";
  const offerInfo = state.kind === "available" ? state.info : state.kind === "error" ? state.info : undefined;
  const notes = offerInfo ? parseReleaseNotes(offerInfo.notes) : [];
  return (
    <>
      <Group title={t("settings.updates.title")}>
        <Row title={t("settings.updates.checkTitle")} hint={statusText(state)}>
          {offerInfo ? (
            <span className="set-buttons">
              {notes.length > 0 && (
                <button type="button" className="btn quiet" onClick={() => setNotesOpen(true)}>
                  {t("banners.update.whatsNew")}
                </button>
              )}
              <button type="button" className="btn" onClick={() => void updates.install()}>
                {t("settings.updates.updateNow")}
              </button>
            </span>
          ) : (
            <button type="button" className="btn" disabled={busy} onClick={() => void updates.check()}>
              {state.kind === "checking" ? t("settings.updates.checking") : t("settings.updates.checkNow")}
            </button>
          )}
        </Row>
        <Row title={t("settings.updates.autoTitle")} hint={t("settings.updates.autoHint")}>
          <Switch
            on={auto}
            label={t("settings.updates.autoAria")}
            onChange={(on) => {
              setAuto(on);
              saveAutoCheck(on);
            }}
          />
        </Row>
      </Group>
      {notesOpen && offerInfo && notes.length > 0 && (
        <ReleaseNotesModal
          info={offerInfo}
          notes={notes}
          onClose={() => setNotesOpen(false)}
          onUpdate={() => void updates.install()}
        />
      )}
    </>
  );
}

/**
 * Help & About: report a bug on GitHub (the form opens with the versions filled in, and the diagnostics are copied to
 * paste into it), copy the diagnostics alone, open the log's folder, see exactly what would be copied; and the app's
 * and the game's versions, the credits and the licence (MIT), with the open-source licences folded away.
 */
function HelpPage({ diag }: { diag: Diagnostics | null }) {
  const { t } = useTranslation();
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
      <Group title={t("settings.help.reportProblem")}>
        <Row
          title={t("settings.help.reportBug")}
          hint={t("settings.help.reportBugHint")}
          detail={t("settings.help.reportBugDetail")}
        >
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
            {t("settings.help.reportBug")}
          </button>
        </Row>
        <Row
          title={t("settings.help.diagnostics")}
          hint={t("settings.help.diagnosticsHint")}
          detail={t("settings.help.diagnosticsDetail")}
        >
          <span className="set-buttons">
            <button type="button" className="btn" disabled={busy} onClick={() => run(async () => copiedText(false, (await copy()).copied))}>
              {t("common.copy")}
            </button>
            <button
              type="button"
              className="btn"
              disabled={busy}
              onClick={() => run(async () => (await api.openLogFolder(), t("settings.help.logFolderOpened")))}
            >
              {t("settings.help.openLogFolder")}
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
            <summary>{t("settings.help.whatIsCopied")}</summary>
            <pre className="set-diag-text">{preview ?? t("common.reading")}</pre>
          </details>
        </div>
      </Group>
      <p className={note?.bad ? "set-note bad" : "set-note"} role="status" aria-live="polite">
        {note?.text}
      </p>
      <UpdatesGroup />
      <Group title={t("settings.help.about")}>
        <Fact title={t("app.name")}>{diag ? t("settings.help.version", { version: diag.app_version }) : "…"}</Fact>
        <Fact title={t("settings.help.game")}>{diag ? gameLine(diag.game_version, diag.layout_exact) : "…"}</Fact>
        <Fact title={t("settings.help.credits")}>{t("settings.help.creditsText")}</Fact>
        <Fact title={t("settings.help.licence")}>{t("settings.help.licenceText")}</Fact>
        <Row
          title={t("settings.help.supportTitle")}
          hint={t("settings.help.supportHint")}
          detail={t("settings.help.supportDetail")}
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
            {t("settings.help.supportButton")}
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
            <summary>{t("settings.help.openSourceLicences")}</summary>
            <pre className="set-diag-text set-notices">{notices ?? t("common.reading")}</pre>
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
  const { t } = useTranslation();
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
    <Modal onClose={onClose} ariaLabel={t("settings.title")} className="settings-modal">
      {(close) => (
        <>
          <div className="modal-bar">
            <h2>{t("settings.title")}</h2>
            <span className="spacer" />
            <div className="set-bar-actions">
              <button
                type="button"
                className="btn quiet set-bar-support"
                onClick={() => void api.openSupport().catch(() => {})}
                title={t("settings.help.supportTitleAttr")}
              >
                <SupportIcon />
                {t("settings.help.supportButton")}
              </button>
              <span className="set-bar-sep" aria-hidden="true" />
              <button className="btn quiet icon" onClick={close} aria-label={t("settings.closeAria")} title={t("settings.closeTitle")}>
                <CloseIcon />
              </button>
            </div>
          </div>
          <div className="set-layout">
            <nav className="set-nav">
              <div role="tablist" aria-orientation="vertical" aria-label={t("settings.pagesAria")} className="set-tabs">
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
                      {settingsPageName(p)}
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
