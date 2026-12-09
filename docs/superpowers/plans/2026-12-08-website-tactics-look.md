# Website "Tactics board" Look Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restyle the built Astro site (`site/`) as the owner's chosen "Tactics board" look: a dressing-room chalkboard.

**Architecture:** Only the look changes. Tokens and base styles are replaced, three small presentational components are added (`ChalkPitch`, `StickyNote`, `PinnedShot`), and the pages are re-laid out. Content, download logic and workflows stay unchanged.

**Tech Stack:** Astro 5.18.2, plain CSS tokens, `@fontsource-variable/caveat`, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-08-website-design.md` ("Look: Tactics board"); reference markup and colours in
`docs/superpowers/specs/2026-12-08-website-mockup-tactics.html`.

## Global Constraints

- One look, no light mode: no `prefers-color-scheme` rule anywhere in `site/src`.
- Colours only from tokens in `site/src/styles/tokens.css`: `--board #16302a`, `--board-deep #122822`, `--chalk #eef3ea`, `--chalk-muted #b5c8bd`, `--chalk-yellow #ffd75e`, `--chalk-red #ff8a7a`, `--wood #5b3d22`, `--note-yellow #fdf3b0`, `--note-blue #cdeefd`, `--note-pink #fdd6cf`, `--ink #2c2614`, plus `--shadow` / `--dust` helpers.
- Text pairs meet WCAG AA (4.5:1): chalk, chalk-muted, chalk-yellow and chalk-red on board and board-deep; ink on all three notes; board-deep on chalk (primary button).
- Fonts: Sofia Sans Condensed 800 uppercase for headings, Hanken Grotesk for text, Caveat only for short accents (`.hand`), never paragraphs.
- Headline: "Know your squad better than your assistant does."
- The safety facts (read-only, offline, SmartScreen) stay on the home page, directly after the hero, and the existing dist tests keep passing.
- Works at 360 px with no sideways scroll. Copy stays true to the app.

## Review Focus

- A visitor with a light system theme gets the board, not a half-light page. → Task 1 css test: no `prefers-color-scheme`.
- Hand-writing creeping into long text (hard to read). → Task 2 dist test: no `<p class="hand">` longer than 60 characters.
- Feature sections with no screenshot yet must still look finished (a chalk diagram), with no broken `<img>`. → Task 3 dist test: each highlighted feature section has an `<img>` or an `<svg>`.
- The download card's SHA-256 overflowing on a phone. → Task 4: `overflow-wrap:anywhere` on `code`, plus a manual check at 360 px.
- Pinned (tilted) screenshots must not cause sideways scroll on a phone. → Task 5 manual check at 360 px; tilt only at ≥ 760 px.

---

### Task 1: Board tokens, fonts and frame

**Files:** Modify `site/src/styles/tokens.css`, `site/src/styles/site.css`, `site/src/layouts/Base.astro`, `site/package.json`; Test `site/tests/css.test.ts`

**Interfaces:** Produces the CSS classes `.board-frame`, `.hand`, `.chalk-h` and `.button.primary` / `.link-hand`, used by later tasks.

- [ ] Step 1: Replace the dark/light test in `css.test.ts` with three tests: `defines every board token` (names from Global Constraints); `has no light mode` (no `prefers-color-scheme` in any `src` file); `text pairs meet WCAG AA` (relative-luminance contrast ≥ 4.5 for each pair in Global Constraints, parsed from `tokens.css`).
- [ ] Step 2: Run `npx vitest run tests/css.test.ts`. Expect FAIL (old tokens).
- [ ] Step 3: Add `@fontsource-variable/caveat` (exact version). Rewrite the tokens. In `site.css`: board background (radial gradient plus a dust layer), heading style, `.hand`, buttons, links, and the wooden ledge under the header. In `Base.astro`, keep the structure and change only the classes.
- [ ] Step 4: Run `npm run build && npx vitest run`. Expect PASS (all suites).
- [ ] Step 5: Commit `feat(site): tactics-board tokens, fonts and frame`.

### Task 2: Home hero, chalk pitch and sticky-note safety strip

**Files:** Create `site/src/components/ChalkPitch.astro` and `site/src/components/StickyNote.astro`; Modify `site/src/pages/index.astro` and `site/src/components/SafetyStrip.astro`; Test `site/tests/dist.test.ts`

**Interfaces:** `ChalkPitch` props `{ labels?: boolean }` (inline SVG: pitch, six chalk players, yellow arrows, red dashed circle; with labels, the hand-written "your best XI" and "thin here: 2 targets"). `StickyNote` props `{ colour: "yellow" | "blue" | "pink"; tilt?: number }` with a slot.

- [ ] Step 1: Dist tests: `index.html` contains "today's team talk" and the headline text; the hero has an `<svg` pitch; the safety strip is three `.sticky` notes whose combined text has read-only, offline and SmartScreen; no `.hand` element with text over 60 characters.
- [ ] Step 2: Run. Expect FAIL.
- [ ] Step 3: Build the hero from the mockup: the wooden-framed board, kicker, headline, sub, primary button and "see features →". The safety strip becomes sticky notes: "Read-only: never changes your game or save" (yellow), "Works offline: nothing leaves your PC" (blue), "Unsigned beta: SmartScreen warns → More info → Run anyway" (pink, with a link to the FAQ). Notes tilt only at ≥ 760 px.
- [ ] Step 4: `npm run build && npx vitest run`. Expect PASS.
- [ ] Step 5: Commit `feat(site): chalkboard hero, pitch drawing and sticky-note safety strip`.

### Task 3: Feature sections on the board

**Files:** Create `site/src/components/PinnedShot.astro`; Modify `site/src/components/FeatureSection.astro`, `site/src/pages/index.astro`, `site/src/pages/features.astro`; Test `site/tests/dist.test.ts`

**Interfaces:** `PinnedShot` props `{ image?: ImageMetadata; alt?: string; diagram: "search" | "profile" | "compare" | "squad" | "list" }`. It renders a taped screenshot, or a small chalk SVG diagram for `diagram` when there is no image. The feature collection gets an optional `diagram` frontmatter field (default `"list"`).

- [ ] Step 1: Dist tests: every highlighted section on `index.html` has `<img` or `<svg`; sections alternate (`.feature.flip` on every second one); on the home page each section shows at most three bullets (`<li>` count ≤ 3).
- [ ] Step 2: Run. Expect FAIL.
- [ ] Step 3: Implement. On the home page, `FeatureSection` takes `limit={3}` (first three bullets; the Features page shows all). Chalk headings with a yellow hand-drawn underline. Set `diagram` in the five highlighted feature files.
- [ ] Step 4: `npm run build && npx vitest run`. Expect PASS.
- [ ] Step 5: Commit `feat(site): feature sections pinned to the board`.

### Task 4: Inner pages

**Files:** Modify `site/src/pages/download.astro`, `faq.astro`, `changelog.astro`, `features.astro`, `404.astro`, and `site.css`; Test `site/tests/dist.test.ts`

- [ ] Step 1: Dist tests: each inner page has a `.hand` kicker; the download page's install steps sit in a `.sticky` card; FAQ `<h2>`s carry `class="chalk-h"`.
- [ ] Step 2: Run. Expect FAIL.
- [ ] Step 3: Implement the calm versions from the spec. No tilt on inner pages, and `code` wraps anywhere.
- [ ] Step 4: `npm run build && npx vitest run`. Expect PASS.
- [ ] Step 5: Commit `feat(site): inner pages on the board`.

### Task 5: Visual check and review

- [ ] Step 1: Serve `dist`. Capture every page at 900 px and 380 px (over CDP, JPEG), and check there's no sideways scroll at 380 px: `document.documentElement.scrollWidth <= 380` for each page.
- [ ] Step 2: Show the owner as Orca inline visuals. Stop the processes I started.
- [ ] Step 3: Fresh reviewer on the branch diff for this plan. Fix any Critical or Important findings by TDD.
