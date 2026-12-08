# Tasks: FontCraft 1.5.0

Each task ends with `cargo test` passing. Commit per story on `release/1.5.0`. No push.

## Phase 1: Setup
- [x] T001 Record the baseline: `cargo test`, `cargo build --release`, `bench.ps1`, binary size, in GATES-1.5.0.md

## Phase 2: Spikes (blocking; report to the owner)
- [ ] T002 [P] Build sample zip, rar, 7z (Arabic names, nested folder, password, damaged) in tests/fixtures/ (rar must be made with WinRAR or supplied by the owner)
- [x] T003 Add `zip`, `sevenz-rust2`, `unrar`, `tray-icon` in Cargo.toml as a trial build (not committed); measure size, check CI targets and unrar license; owner approves the new size budget
- [ ] T004 [P] Spike in src/tray.rs: hide the eframe window, then show it from a tray click and from a second process
- [ ] T005 [P] Reproduce the blank pinned icon with the portable build; confirm the AppUserModelID cause

## Phase 3: US1 - Opens like a real app (MVP)
**Test**: quickstart.md steps 3-4.
- [ ] T006 [US1] Set the AppUserModelID only when installed, in src/main.rs `set_app_id`, with a test
- [ ] T007 [US1] Single instance (named mutex, show existing window) in src/tray.rs; `--screenshot` exempt
- [ ] T008 [US1] Tray icon and menu; X hides on Windows; wire in src/main.rs
- [ ] T009 [US1] "Start with Windows" (Run key) and `--hidden` in src/tray.rs, with a test of the value written
- [ ] T010 [US1] Release the single-instance lock before `restart` in src/update.rs; test the update restart by hand
- [ ] T011 [US1] Make install-over and uninstall quit a hidden FontCraft, and remove the Run value on uninstall, in packaging/windows/FontCraft.iss

## Phase 4: US2 - Compressed fonts
**Test**: quickstart.md step 5.
- [ ] T012 [US2] Failing tests in src/archive.rs: each format, Arabic names, `..` entries stay inside, limits, password, damaged, no second extraction
- [ ] T013 [US2] Implement extraction in src/archive.rs per data-model.md
- [ ] T014 [US2] Dropped and picked archives go through src/added.rs on a background thread; update the notice and the file dialog filter
- [ ] T015 [US2] Archives in added folders are extracted during the scan in src/scan.rs; check those fonts can be turned on and off
- [ ] T016 [US2] Rescan added folders when shown from the tray, in src/app.rs, without duplicating faces (test)

## Phase 5: US3 - Character map
**Test**: quickstart.md step 6.
- [x] T017 [US3] Test and implement listing a face's characters in src/charmap.rs
- [x] T018 [US3] Characters tab with visible-rows-only grid, click to copy, U+XXXX; wire into `details` in src/app.rs

## Phase 6: US4 - Support card
**Test**: quickstart.md step 7.
- [ ] T019 [P] [US4] Generate assets/instapay-qr.png from the owner's link; owner scans it
- [ ] T020 [US4] Card with QR, copy link, Buy Me a Coffee in src/support.rs (fixed URLs, tests updated); button in src/app.rs `support_card`

## Phase 7: US5 - FontBase import
**Test**: quickstart.md step 8.
- [ ] T021 [US5] Spike: read folders, collections, favorites from a COPY of FontBase data; **stop and ask the owner if it cannot be read reliably**
- [ ] T022 [US5] Failing tests with a small made-up fixture in src/fontbase_import.rs: counts, merge, second import adds nothing
- [ ] T023 [US5] Implement the reader and merge in src/fontbase_import.rs
- [ ] T024 [US5] Button (only when FontBase data exists), summary and confirm in src/app.rs

## Phase 8: Release prep (no publishing without the owner's OK)
- [ ] T025 [P] Version 1.5.0 in Cargo.toml; 3-6 bullets in assets/whats-new.md
- [ ] T026 [P] README.md (new features, fix "Not in version 1") and site/ (setup.exe as main download)
- [ ] T027 Run quickstart.md; record results in GATES-1.5.0.md
- [ ] T028 After the owner releases: winget manifest via scripts/winget-manifest.mjs

## Dependencies
T001-T005 first. US1 before T016. US3, US4, US5 are independent of each other.

## MVP
Phases 1-3.
