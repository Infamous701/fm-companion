# macOS Support Plan (Milestone 3)

Last updated: 2026-12-01  
Status: **Parked** (no Mac currently available; see `docs/backlog.md`).

This document captures what can be prepared for macOS without owning a Mac, what genuinely requires a real macOS machine running Football Manager, and practical ways to bridge the gap when resuming Milestone 3.

---

## 1. What can be done without a Mac (via GitHub Actions)

GitHub Actions provides Apple Silicon (`macos-latest`) runners, so most of the build, packaging, and scaffolding work can be done and verified in CI from Windows:

- **Build and package the Tauri desktop app (`.app` / `.dmg`)**: The React/TypeScript UI, `fm-store`, `fm-layout`, and `fm-save` are already cross-platform. A macOS job in `.github/workflows/ci.yml` can verify that the workspace and Tauri bundle compile cleanly on `aarch64-apple-darwin` (and optionally `x86_64-apple-darwin`).
- **Viewer-only mode**: Once compiled for macOS, the desktop app can open and browse an existing `fm-companion.db` without needing the scanner.
- **macOS save-file discovery in `fm-save`**: Add default Local `.fm` save lookup under `~/Library/Application Support/Sports Interactive/Football Manager 27/games/` alongside the Windows Documents path.
- **Cross-platform gating & abstractions**:
  - Keep Windows-only OS calls behind `#[cfg(windows)]` (already started in `crates/fm-memory/src/lib.rs`).
  - Add a stub or trait-compatible `crates/fm-memory/src/macos.rs` module implementing `ProcessMemory`.
  - Prepare **Itanium C++ ABI / Clang RTTI** and `libc++` string-decoding support in `fm-scan` alongside the existing MSVC RTTI / MSVC `std::string` implementation (macOS FM binaries are compiled with Clang, not MSVC).

---

## 2. What requires a real Mac running FM27

Three parts cannot be verified in CI or on Windows alone:

1. **Discovering and verifying macOS memory offsets**:
   - The macOS binary (`ARM64`, Clang + `libc++`) has a different ABI, RTTI layout, `std::string` representation, struct padding, and potentially different class/field offsets from Windows `game_plugin.dll`.
   - Creating and verifying `layouts/fm27-<version>-macos.json` requires running `fm-cli diagnose` and `fm-cli probe` against a live macOS FM27 process.
2. **Validating memory reading against SIP and Hardened Runtime**:
   - On macOS, external `task_for_pid()` / `mach_vm_read_overwrite()` is restricted by System Integrity Protection (SIP) and Hardened Runtime on signed apps.
   - As noted in `docs/design.md`, macOS may require an alternative read-only mechanism (such as a dylib loaded at launch via `DYLD_INSERT_LIBRARIES`, or an entitled/elevated reader), and testing which mechanism works cleanly without breaking the game requires the actual macOS FM27 `.app` bundle.
3. **Code signing and notarization (for public releases)**:
   - macOS Gatekeeper blocks unsigned `.app`/`.dmg` downloads with warnings.
   - Public distribution requires an Apple Developer Program membership ($99/year) for Developer ID signing and `xcrun notarytool` notarization (which can be automated in GitHub Actions once the signing certificate is configured).

---

## 3. Practical ways to support macOS without owning a Mac

| Option | Typical cost | Notes |
|---|---|---|
| **Community Mac tester(s)** | Free | Build `fm-cli` on GitHub Actions, have 1–2 Mac FM27 players run `fm-cli diagnose` / `probe` and share outputs to map offsets and verify scans. |
| **Short-term cloud Apple Silicon Mac rental** (e.g. Scaleway Mac mini, MacStadium, MacinCloud) | ~$3–$15/day (or hourly) | Rent a physical Apple Silicon Mac with VNC/Screen Sharing for a weekend, install Steam + FM27, probe offsets and verify the scanner, then shut it down and let CI handle future builds. Prefer physical Apple Silicon hosts over headless VMs so Metal/GPU works for FM27. |
| **Used M1 Mac mini** | ~$250–$350 one-time | Only worthwhile if planning to maintain macOS layouts across every FM patch and future edition long-term. |

---

## 4. Suggested sequence when resuming Milestone 3

1. Add a `macos-latest` compile/test job in `.github/workflows/ci.yml` (initially with a stub/unimplemented macOS `fm-memory` backend so the workspace and Tauri UI build cleanly on macOS).
2. Add macOS save-folder discovery in `fm-save`.
3. Add Itanium C++ RTTI / `libc++` string-decoding support in `fm-scan` with unit tests against `FakeMemory`.
4. Use a Mac tester or short cloud Mac rental to test the `fm-memory` macOS backend against live FM27, run `fm-cli diagnose` / `probe`, and create/verify `layouts/fm27-<version>-macos.json`.
5. Set up macOS release bundling (and signing/notarization if releasing publicly) in GitHub Actions.
