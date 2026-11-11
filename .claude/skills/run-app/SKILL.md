---
name: run-app
description: Launch the FM Companion desktop app (Tauri 2 + React) on Linux under a virtual display and screenshot it. Use when asked to run, start, or screenshot the app, or to check a UI change in the real app.
---

# Run the FM Companion app on Linux

The app is a Tauri 2 shell (`app/src-tauri`, crate `fm-app`) with a React UI (`app/`).
On Linux there is no game and the scan is unsupported, so the app opens with an empty
database and shows "Scan failed: only Windows is supported for now". That is expected.

Run every command from the repo root unless it says otherwise.

## 1. One-time setup

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev xvfb imagemagick xdotool
cd app && npm install && cd ..
cargo build -p fm-app          # debug build, about 5 minutes cold
```

Use the debug build here. A debug Tauri build loads the UI from the Vite dev server
(`devUrl` in `app/src-tauri/tauri.conf.json`), so the dev server must be running.

## 2. Start the UI dev server

```bash
cd app && npm run dev          # serves http://127.0.0.1:1420/ ; keep it running
```

## 3. Start a virtual display and the app

```bash
Xvfb :99 -screen 0 1400x900x24 &
mkdir -p "${TMPDIR:-/tmp}/fmc-run"     # scratch folder for the empty test database
DISPLAY=:99 FM_DB="${TMPDIR:-/tmp}/fmc-run/fm-companion.db" \
  FM_LAYOUTS="$PWD/layouts" WEBKIT_DISABLE_COMPOSITING_MODE=1 \
  target/debug/fm-app &
sleep 30                       # first window takes a while
```

`FM_DB` points at a scratch database so nothing in the repo is written.
`WEBKIT_DISABLE_COMPOSITING_MODE=1` avoids a blank window under Xvfb.

## 4. Look at it

```bash
DISPLAY=:99 import -window root "${TMPDIR:-/tmp}/fmc-run/screen.png"
```

Open the PNG with the Read tool and check it is not blank. Expected: the top bar
(Players, Verify data, Database), the command bar, the filter panel, and the
"Scan failed" banner.

To drive a click (tab names are at the top bar, roughly x=230 Players, x=330 Verify,
x=455 Database at 1400 px wide):

```bash
DISPLAY=:99 xdotool mousemove 455 27 click 1
```

## 5. Stop

```bash
pkill -f target/debug/fm-app; pkill -f vite; pkill Xvfb
```

## Notes

- Verified on Linux (Ubuntu 24.04 container): the app launches, the Players and Database
  tabs render, and the scan reports the Windows-only message.
- Not verifiable here: real data, the Verify view against the game, Windows behaviour.
  Those need Windows with FM27 loaded.
- Do not commit `fm-companion.db`, screenshots or `node_modules`.
