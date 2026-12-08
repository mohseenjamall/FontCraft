# Implementation Plan: FontCraft 1.5.0

**Branch**: `release/1.5.0` | **Date**: 2026-12-07 | **Spec**: [spec.md](spec.md)

## Summary
Five additions: proper pinning and background running, compressed fonts, character map, in-app
support card, FontBase import. Decisions in [research.md](research.md).

## Technical Context
- **Language**: Rust 2024, eframe/egui 0.37 (glow), vendored epaint.
- **New dependencies**: `tray-icon` (Windows), `zip`, `sevenz-rust2`, `unrar`; FontBase reader
  library chosen in T021. Existing: `ttf-parser`, `sha2`, `winreg`, `windows-sys`.
- **Storage**: text files in the app data folder; see [data-model.md](data-model.md).
- **Testing**: `cargo test` (139 pass at last gate), `bench.ps1`, `--screenshot`.
- **Targets**: Windows 10/11; macOS and Linux keep building.
- **Budgets**: ready <= 2.2 s (already 2.27-2.32 s: must not get worse), working set <= 110 MB
  (104 now), binary budget 9,000,000 bytes (owner approved 2026-12-08, was 7,707,034).
- **Size**: new dependencies will exceed that budget. Estimate 8.2 MiB, **not measured**; T003
  measures and the owner approves the new figure before story work.

## Constitution Check
| Principle | Result |
|---|---|
| I. Never harm fonts | Pass: archives and FontBase read-only; extraction only into our folder |
| II. No reinventing | Pass: libraries and platform features |
| III. Budgets | Size budget 9,000,000 bytes, approved by the owner after T003 |
| IV. Tests | Pass: tasks include tests for archive, import, charmap, tray state |
| V. Small modules | Pass: `archive.rs`, `tray.rs`, `charmap.rs`, `fontbase_import.rs` |

## Project Structure
```text
src/
  tray.rs              new  clock icon, single instance, start with Windows
  archive.rs           new  list and extract fonts from zip/rar/7z
  charmap.rs           new  Characters tab
  fontbase_import.rs   new  read FontBase data, merge
  support.rs           card instead of opening the site
  main.rs app.rs added.rs scan.rs update.rs   wiring
packaging/windows/FontCraft.iss
assets/ instapay-qr.png, whats-new.md
```

## Order
Spikes (size, hidden window, pin) -> US1 -> US2 -> US3 -> US4 -> US5 -> release prep.
