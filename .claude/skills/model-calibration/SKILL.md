---
name: model-calibration
description: Workflow for fitting, validating, and exporting FM Companion predictive models (CA, potential, player/staff growth forecasts, and role scoring weights) from research/ into models/ and roles/. Use when updating model parameters or re-running calibration experiments.
---

# Calibrating & Updating Predictive Models

Models are data-driven JSON files loaded by the app and store:
- `models/fm27-ca.json`
- `models/fm27-potential.json`
- `models/fm27-player-forecast.json`
- `models/fm27-staff-potential.json`
- `roles/fm27.json`

Calibration scripts and datasets live under `research/` (`research/growth/`, `research/potential/`, `research/roles/`).

## 1. Protect Live Data & Capture Inputs

1. Never run experimental scripts against the root `fm-companion.db` — copy it first (or use existing simulation snapshots under `research/growth/sim-*.db`).
2. When capturing raw 0-100 attributes from the running game, always use `--release`:
   ```powershell
   cargo run --release -p fm-cli -- raw-attributes ...
   ```
3. Check the local README/report in the relevant subfolder first (`research/growth/REPORT.md`, `research/potential/README.md`, `research/roles/README.md`) to match existing dataset formats and conventions.

## 2. Fit & Validate on Held-Out Data

1. Always evaluate candidate changes on **held-out splits** (e.g., a second club or held-out players/seasons) — never adopt a weight or offset that only improves training fit.
2. Check edge cases explicitly:
   - Age boundaries (youth 15–17, peak 24–27, declining 28+).
   - Large CA/PA gaps and attribute range bounds (1–20 / 0–100).
   - Goalkeepers vs. outfield players and mirrored positions (DR/DL, AMR/AML).

## 3. Export, Test, & Document

1. Export the updated JSON into `models/` or `roles/fm27.json` while keeping the schema expected by `crates/fm-store` and `app/src/`.
2. Run Rust and frontend tests to verify deserialization and golden/regression checks:
   ```powershell
   cargo test --workspace
   cd app
   npm test
   ```
3. Record the dataset used, held-out metrics (before vs. after), and any caveats in `docs/potential.md`, `docs/research.md`, or `docs/backlog.md`.
