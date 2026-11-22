---
name: windows-ui-check
description: Launch the FM Companion Tauri desktop app on Windows against a safe copy of fm-companion.db, inspect or screenshot UI changes via WebView2 remote debugging (CDP), and check app logs. Use when asked to run, verify, or screenshot a UI change on Windows.
---

# Verify the FM Companion UI on Windows

Use this workflow to test or visually inspect the Tauri 2 desktop app (`fm-app`) on Windows without modifying the live `fm-companion.db`.

## 1. Prepare a Scratch Copy of the Database

Shortlists, notes, settings, and scans write to SQLite. Never point an automated UI check at the root `fm-companion.db`.

```powershell
$scratch = Join-Path $env:TEMP "fmc-ui-check"
New-Item -ItemType Directory -Force -Path $scratch | Out-Null
Copy-Item -Force "fm-companion.db" (Join-Path $scratch "fm-companion.db")
```

## 2. Build (or Use Dev Mode)

- **Fast check of built app (recommended for CDP inspection)**:
  ```powershell
  cd app
  npm run build
  cd ..
  cargo build -p fm-app
  ```
- **Interactive hot-reload dev mode**:
  ```powershell
  $env:FM_DB = Join-Path $env:TEMP "fmc-ui-check\fm-companion.db"
  cd app
  npm run tauri dev
  ```

## 3. Launch with WebView2 Remote Debugging (CDP)

To drive, inspect DOM state, or screenshot the running window without touching the mouse:

```powershell
$env:FM_DB = Join-Path $env:TEMP "fmc-ui-check\fm-companion.db"
$env:FM_LAYOUTS = (Resolve-Path "layouts").Path
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9333"
Start-Process "target\debug\fm-app.exe"
```

Connect via Chrome DevTools Protocol on `http://127.0.0.1:9333` (e.g., Chrome DevTools MCP or a CDP client) to inspect elements, click tabs, or capture screenshots.

## 4. Check Logs and Clean Up

- Runtime logs (startup, window close, exit, panics):
  `%APPDATA%\dev.fmcompanion.app\app.log`
- Stop `fm-app.exe` when done and remove or ignore the temp folder.
- Never commit screenshots, `fm-companion.db`, or temporary copies.
