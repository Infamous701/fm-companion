# Public website — design

Date: 2026-12-08. Status: approved by the owner 2026-12-08.

## Intent

FM Companion's beta will be announced on the FM Discord, Sortitoutsi and `r/footballmanagergames`. People arriving
from those posts need one public place that (1) shows everything the app does, (2) lets them download it, and
(3) tells them straight away that it is safe. The code repository (`Infamous701/fm-companion`) is private and
stays private, so the site, not GitHub, is where the download lives.

Success: a forum reader who has never heard of the app understands within a minute what it does, trusts that it only
reads the game, and has the installer, without needing a GitHub account or seeing the repo.

## Goals

- A showcase of every user-facing feature, with real screenshots from the app.
- The download of the Windows installer from the site itself, with its SHA-256 checksum.
- A short safety section near the top: read-only (never writes to game memory, never injects), works offline, the
  beta is unsigned so Windows SmartScreen warns on install ("More info → Run anyway").
- Credits for FMSuperScout (MIT) and tdg6661 for the offsets (the project's rule for the README applies here too).
- A changelog / "What's new" page, so testers see their reports led to fixes.
- A "not affiliated with Sports Interactive or SEGA" line; no FM or SI logos or artwork.
- Free to run: hosted at `https://fm-companion-4a8.pages.dev` (Cloudflare Pages).

## Non-goals (for now)

- **Reviews**: parked by the user (2026-12-08). The design discussed: star rating + short comment, held for the
  owner's approval, display name only; read in a private admin page with a ping per new entry. Revisit later.
- **A bug-report form on the site** (follow-up, after launch): a form posting to a Cloudflare Worker that creates the
  issue in the feedback repo through the GitHub API (fine-grained token, Issues write on that repo only, kept as a
  Worker secret), behind Cloudflare Turnstile and a per-visitor rate limit; labels `from-website`, `needs-triage`;
  no email in the public issue (if a reply email is collected, it is kept privately, e.g. in D1); screenshots to R2
  with a link. Built once the beta shows people without GitHub accounts giving up. Launch uses the plain link.
- **A "Report a bug" button in the app** (follow-up, its own small change; `docs/backlog.md` item "Bug reporting from
  the app"): opens the feedback repo's bug form with app version, FM version, platform and layout match prefilled
  through the issue form's URL parameters (field ids), and copies sanitized recent log lines to the clipboard.
- **Interactive demo** of the app's screens with sample data (option 3 in the discussion): wanted later, built on top
  of this site, not now.
- A custom domain. `fm-companion.dev` and `fm-companion.com` were unregistered on 2026-12-08 (RDAP); buying one
  (~$10–12/yr) and pointing it at the same site is a later, few-minute change.
- Mac downloads (Mac support is parked).

## Anti-goals

- Anything that makes the app look like an official Sports Interactive product.
- Tracking or analytics that collect personal data. (Cloudflare's cookieless Web Analytics is acceptable if wanted.)
- Publishing anything from the private repo beyond the built site and the installers.
- A site that drifts out of date with the app: claims on the site must be true of the build offered for download.

## Constraints

- Hosting: Cloudflare Pages free tier — no bandwidth charge, **25 MiB per file**, 20,000 files per deployment.
  If the installer ever exceeds 25 MiB, host it in Cloudflare R2 (10 GB free, no download charge) instead; the site's
  download links do not change shape.
- The repo is private: deploy by direct upload from GitHub Actions (`wrangler pages deploy`), not by Cloudflare's
  Git integration (which would also work with a private repo, but cannot carry the freshly built installer).
  Needs two repository secrets: `CLOUDFLARE_API_TOKEN` (Pages edit only) and `CLOUDFLARE_ACCOUNT_ID`.
- Installers are not built yet: `bundle.active` is `false` in `app/src-tauri/tauri.conf.json` and Phase 1 of
  `docs/release-plan.md` (bundling layouts, app-data database) is not done. The site can be built and deployed
  before that, with the download button showing "Coming soon" until the first beta installer exists.
- The project's UI conventions (tokens, no Tailwind, Lucide icons through one file) apply to `app/`. The site follows
  the same spirit: plain CSS with the app's colour tokens and fonts.

## Approaches considered

1. **Astro static site in `site/`** — features and changelog as Markdown files, plain HTML output, the app's
   tokens and fonts reused, small interactive pieces later (forms). **Chosen** (user, 2026-12-08): fits a
   mostly-words-and-screenshots site that grows every release.
2. **Hand-written HTML/CSS** — no tooling, but every changelog entry and shared header/footer is edited by hand
   across pages. Rejected: tedious once there is more than one page.
3. **React site reusing the app's components** with a clickable demo on sample data — the most impressive, by far
   the most work (components expect the Rust backend), weaker for search engines. **Later**, on top of option 1.

## Design

### Pages

- **Home (`/`)**
  - Hero: name, one-line pitch ("Search, compare and plan your Football Manager save outside the game"), a large
    screenshot, the Download button (version + size, "Windows 10/11 · FM27"), and a link to the features.
  - Safety strip, directly under the hero: read-only, offline, unsigned-beta SmartScreen note, with a link to the FAQ.
  - Feature highlights: 5–6 sections, each a heading, two or three sentences and a screenshot, linking to the full
    features page.
  - Footer: credits (FMSuperScout, tdg6661), "not affiliated with Sports Interactive or SEGA", links.
- **Features (`/features`)** — every feature, grouped as the app is: Players (search box, filter panel, columns,
  role and season stat filters), Profiles (attributes at PA, roles, injuries, stats tab, photos and badges from the
  user's own graphics packs), Compare, Shortlists and notes, Squad (Overview, Players pitch with CA / Forecast / PA,
  Analysis, Staff), Clubs and nations, Staff, themes and settings. One Markdown file per group in
  `site/src/content/features/`.
- **Download (`/download`)** — the latest installer, its SHA-256, how to verify it (`Get-FileHash`), install steps
  including the SmartScreen prompt, requirements (Windows, FM27 with a save loaded; game versions supported, from the
  layout files), and links to older versions.
- **What's new (`/changelog`)** — one Markdown file per release in `site/src/content/changelog/`, newest first.
- **FAQ (`/faq`)** — is it safe / can it get me banned or corrupt my save (read-only, never writes, works offline),
  why SmartScreen warns, what happens after an FM update (the amber "New game version" banner), where data is kept,
  Steam / Epic / Xbox, why photos need a graphics pack.

### Downloads

- Files at fixed addresses: `/download/fm-companion-<version>-setup.exe` (NSIS) and `.msi`, plus
  `/download/SHA256SUMS-<version>.txt`.
- A small hand-edited `site/src/data/releases.json` (version, date, prerelease flag, FM versions) drives the
  download button, the download page and older-version links; the owner adds an entry with each release's changelog
  file. Sizes and SHA-256 are worked out by CI at deploy time.
- Later, the in-app updater (Phase 2 of `docs/release-plan.md`) can read its `latest.json` from the same site.

### Bug reports: the public feedback repo

- A new **public** repo, `Infamous701/fm-companion-feedback` (agreed 2026-12-08), holding no code: a README (what it
  is for, a link to the site, "don't paste personal details") and the issue forms from this repo's
  `.github/ISSUE_TEMPLATE/` (bug report, new FM patch / layout request, feature request), reworded so nothing points
  at the private code. Created by the owner's OK at build time, since it is public.
- The site's "Report a bug" button links straight to `…/fm-companion-feedback/issues/new?template=bug_report.yml`;
  "Request a feature" likewise. Forum threads remain the fallback for people without a GitHub account.
- Linking with the private code repo: commits and PRs close public issues with
  `Fixes Infamous701/fm-companion-feedback#N` (testers see the issue closed, not the private commit); issues can be
  transferred public → private when they become internal work; a GitHub Projects board can show both repos.
- The bug form gets ids on its fields (`app_version`, `fm_version`, `platform`, `layout`) so the app button
  (follow-up) can prefill them.
- When reviews come back, GitHub Discussions on this repo is a candidate home for them.

### Look: "Tactics board" (chosen by the owner 2026-12-08, replacing the first plain look)

The owner found the first build bland and picked mockup E of nine (A–I) because it is unique and matches FM's
tactics-and-management feel: a dressing-room chalkboard. Mockup: `docs/superpowers/specs/2026-12-08-website-mockup-tactics.html` (its
markup and colours are the reference).

- **One look, no light mode.** The board is the brand: chalkboard green (radial `#16302a` → `#122822`) everywhere,
  whatever the visitor's system theme. Colours stay tokens in `tokens.css`: board, board-deep, chalk `#eef3ea`,
  chalk-muted `#b5c8bd`, chalk-yellow `#ffd75e` (accent, links, the Download link), chalk-red `#ff8a7a`
  (warnings, "thin here"), wood `#5b3d22`, and three sticky-note papers (yellow `#fdf3b0`, blue `#cdeefd`,
  pink `#fdd6cf`) with dark ink. The token test checks one complete set and WCAG AA contrast for text pairs.
- **Fonts, self-hosted:** Sofia Sans Condensed 800 uppercase for headings, Hanken Grotesk for text (both as the app),
  Caveat for hand-written accents (`@fontsource-variable/caveat`). Hand-writing is only for short accents
  ("today's team talk:", labels on drawings, sticky notes, "see features →"), never for paragraphs or the FAQ.
- **Frame:** the page is the board; the header sits on a wooden ledge (a `wood` strip under the nav), and the
  hero board has the wooden frame. A faint chalk-dust texture (CSS dots) over the board.
- **Home:** the mockup's hero (hand-written kicker, uppercase headline "Know your squad better than your assistant
  does.", chalk-white Download button with a hard shadow, "see features →"), a chalk pitch drawing (players as
  chalk dots, yellow arrows, red dashed circle) that later frames a real screenshot; a sticky-note strip (Find /
  Compare / Read-only. Offline. Free.); then the feature highlights.
- **Feature sections:** alternate left/right; heading in chalk caps, summary, three short bullets; beside each a
  screenshot "pinned" to the board (slight tilt, tape corners), or a small chalk diagram until the screenshots
  exist. Bullets cut to three per section on the home page; the Features page keeps the full lists.
- **Inner pages (Features, Download, What's new, FAQ):** the same board, calmer: no tilt, hand-writing only for the
  page kicker; long text in Hanken on the board at a comfortable width; files and checksums on a sticky-note-style
  card; FAQ questions as chalk headings with a short yellow underline.
- **Buttons and links:** primary = chalk-white button, dark ink, hard shadow; secondary = hand-written link with an
  arrow; links chalk-yellow, underlined.
- Phone width: the pitch drawing moves under the text, sticky notes stack, the wooden frame thins to 6 px.

### Screenshots

- Taken from the real app with the `windows-ui-check` workflow (scratch copy of the database, isolated WebView2
  profile), saved to `site/src/assets/screens/`, refreshed when a feature changes. Use a save whose name and manager
  name the owner is happy to show publicly.

### Repo layout and deploy

- `site/` — Astro project with its own `package.json`, separate from `app/`.
- `.github/workflows/site.yml` — on pushes to `main` touching `site/**`: build and `wrangler pages deploy` to the
  `fm-companion` Pages project.
- `.github/workflows/release.yml` is unchanged: it still makes a draft GitHub release in the private repo. When the
  owner publishes it (it stays private), `site.yml` runs, downloads the installers listed in `releases.json` from the
  private releases, checks the 25 MiB limit, hashes them, builds and deploys. A Pages deploy replaces every file, so
  every deploy re-fetches all listed installers.
- `README.md` links to the site.

### Tips

None: the site is not part of the app, so no start-screen tip.

## Left to the builder

- Astro version and project setup, content collection schemas, image handling.
- Exact copy for the hero and feature sections (drawn from `CLAUDE.md` and the app as built; plain words).
- Wrangler setup and the Pages project creation steps (the owner creates the Cloudflare account and the API token).

## Calls made by Claude (owner to check)

- The site can go live before the first installer, with the download button reading "Coming soon".
- The private GitHub release is where installers are kept: the owner publishes it (it stays private) and each site
  deploy fetches from it.
- Tokens copied from the app, not imported.
- Screenshots from a save whose name and manager name the owner is happy to show.
- No analytics, or only Cloudflare's cookieless counts.
