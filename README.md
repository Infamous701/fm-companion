# FM Companion

**Know your squad better than your assistant does.** FM Companion reads your running Football Manager 27 save and
shows you every player, your best XI, where you're thin and who could fix it. Search, compare and plan outside the
game. It never changes the game.

**[Download](https://fmcompanion.pages.dev/download)** ·
[Features](https://fmcompanion.pages.dev/features) ·
[FAQ](https://fmcompanion.pages.dev/faq) ·
[Report a bug](https://github.com/Infamous701/fm-companion/issues/new?template=bug_report.yml) ·
[Request a feature](https://github.com/Infamous701/fm-companion/issues/new?template=feature_request.yml) ·
[Support on Ko-fi](https://ko-fi.com/manosankardev)

Free and open source. Windows 10/11, Football Manager 27. In public beta: 0.9.0-beta.2 reads FM27 27.0 to 27.2.

![The Players list filtered to PA 150 or more, age 21 or under and best position ST or AML, with photos, badges and flags, and the filter panel open beside it.](site/src/assets/screens/showcase-photos.png)

## What you can do with it

- **Find any player.** Type what you want in one search box, like `pa 150- age -21 pos st`, or pick it in a filter
  panel: every attribute, position, contract, value, wage, reputation, traits, injuries, internationals and season
  stats. Choose and arrange the columns, and save the views you use.
- **Read a player properly.** Every attribute, personality and hidden attributes, his best roles and positions, and
  what a youngster could look like at his potential (a `CA | Forecast | PA` switch). Injuries, season stats per 90,
  and a private note on anyone.
- **Compare side by side.** Two to five players or staff, with the best in each row highlighted and the weakest in
  red.
- **Plan your squad.** Your best XI, budgets and wages, contracts running down, injuries by area, cover for every
  position in your tactic, transfer targets you can afford, the formations that suit your squad, and staff who would
  improve your coaching, recruitment and medical teams.
- **Keep shortlists.** As many named lists as you like, of players and staff together.
- **Staff, clubs and nations.** Search coaches and scouts like players; every club's finances, facilities and squads;
  every national team at every age level.
- **Your pictures.** Player photos, club badges and flags from the graphics packs you already have installed.

See them all, with screenshots, on the [features page](https://fmcompanion.pages.dev/features).

## Is it safe?

- **Read-only.** It opens the game with read-only access and copies what it reads into its own database. It never
  writes to the game's memory, never injects anything into the game, and never changes your save or any game file.
  If a read fails halfway, it throws that read away and keeps your last one.
- **Offline.** No account, no sign-in, no tracking. Nothing about you or your save is sent anywhere. The only time
  it goes online is to check the website for a new version of itself. The website counts those checks and its
  downloads as daily totals, keeping nothing about you (no IP address, no cookie).
- **Single-player.** It is meant for Football Manager's career mode.
- **Open source.** All the code is here, under the MIT licence.

## Getting started

1. Download the installer from the [download page](https://fmcompanion.pages.dev/download) and run it. It installs
   for your Windows account only, so it needs no administrator rights.
2. Windows SmartScreen may say it "protected your PC", because the beta is not code-signed yet. Click
   **More info**, then **Run anyway**. ([Why?](https://fmcompanion.pages.dev/faq#windows-warning))
3. Start Football Manager 27 and load your save, then open FM Companion. It reads the save and is ready in about a
   minute.
4. Play on. When you want fresh numbers, click the refresh button on the status pill in the top bar ("Update from
   the game"). Without the game running, it shows your last read.

New versions of FM Companion install themselves from inside the app and keep your data.

**After a Football Manager update** the app may meet a game version it hasn't been checked with. It says so with an
amber "New game version" banner: if it can still read the game it carries on, and if it can't, it keeps your last
read and writes nothing. A new version of the app follows, usually soon after the update.

**Steam, Epic and Xbox / Game Pass:** it is built and tested on the Xbox / Game Pass version. Steam and Epic should
work the same way; if yours doesn't, please [report it](https://github.com/Infamous701/fm-companion/issues/new?template=bug_report.yml)
and say which store you play on.

**Your data** lives in your Windows user profile (`%APPDATA%\dev.fmcompanion.app`): one database with what it read
from your saves, your shortlists and notes, and a log file. Uninstalling removes the app; delete that folder too if
you want your data gone.

## Feedback

Found a bug or want something added? Use the [issue forms](https://github.com/Infamous701/fm-companion/issues/new/choose)
(a free GitHub account is needed). In the app, **Settings > Help & About > Report a bug** opens the form with the
versions filled in and copies diagnostics you can paste (your Windows user name, folders and save name are left
out). Reports are public, so don't paste personal details.

## For developers

FM Companion is a Rust scanner (`crates/`) that reads the game's memory through the OS and writes SQLite, and a
Tauri 2 desktop app with a React + TypeScript UI (`app/`). Game offsets are data, in `layouts/*.json`, never in code.

```
cargo build --workspace
cargo test --workspace
cd app && npm install && npm run tauri dev
```

- `docs/design.md`: architecture, repository layout and scanner design.
- `docs/fields.md`: every game field read, with its offset and whether it has been checked.
- `docs/verification.md`: what has been checked against the running game, and how.
- `docs/backlog.md`: what is open, deferred or decided against.
- `CLAUDE.md`: the detailed current state and the commands.
- `site/`: the website, an Astro static site.

Supported now: FM27 27.0 to 27.2 on Windows (database schema v36). Mac support and "Open in FM" are parked.

## Credits

The memory offsets in `layouts/` come from:

- **FMSuperScout** (MIT licence), <https://github.com/mavarobli/FMSuperScout>, `core/Fields.cs`.
- **tdg6661**, whose Cheat Engine tables FMSuperScout's offsets credit.

The FM27 offsets used have been checked against a running game; what was checked, and how, is in
`docs/verification.md`, and every field read is listed in `docs/fields.md`. The scanner code here is new Rust code;
no encoded Cheat Engine script was decoded or decompiled.

The base list of each role's key and preferable attributes (`roles/fm27.json`) comes from:

- **edgardavids8**, "FM26: Important Attributes for Every Role", on **sortitoutsi.net** (content
  75078, 2025-11-08). The FM27 lists were then checked against the game's own profile screens.

Fonts: Hanken Grotesk, Sofia Sans Condensed and Caveat, under the SIL Open Font License 1.1.

## Licence

MIT; see `LICENSE`. The licences of the open-source software built into the app are in
`app/src-tauri/THIRD-PARTY-NOTICES.txt` (shown in the app under Settings > Help & About; rebuilt by
`node scripts/third-party-notices.mjs`, and by every release build).

Football Manager and its data belong to Sports Interactive. FM Companion is a fan-made tool, not affiliated with or
endorsed by Sports Interactive or SEGA.
