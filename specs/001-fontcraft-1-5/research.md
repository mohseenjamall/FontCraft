# Research

## Archive extraction
- **Tested 2026-12-07**: Windows `tar.exe` (system code page 1252) skips every entry with an
  Arabic name, for zip and 7z, with `hdrcharset=UTF-8` and `LC_ALL=.UTF-8` too (exit 1, 0 files).
- **Decision**: in-process libraries: `zip` (deflate only), `sevenz-rust2`, `unrar`. This replaces
  the tar.exe choice in the approved design.
- **Unverified**: size cost, macOS/Linux builds, unrar license terms next to MIT. Checked in T003;
  stop and ask the owner if any is a problem.
- **Rejected**: tar.exe (above); calling the 7-Zip program (not present on every machine).

## Staying in the background
- **Decision**: `tray-icon` crate; one instance via a named mutex plus showing the existing window
  (`windows-sys`, already used); "Start with Windows" via the HKCU Run key (`winreg`, already used).
- **Unverified**: whether eframe keeps processing events while its window is hidden. T004 spike.
- **Known traps**: the updater restarts by spawning the exe (`update::restart`), which the single
  instance would swallow; the installer's close request would only hide the window.

## Pinning
- **Likely cause, not reproduced**: `set_app_id()` gives the portable exe an ID that no shortcut
  carries. Fix: set it only when installed (`unins000.exe` beside the exe). T005 reproduces first.

## FontBase data
- Chromium IndexedDB (LevelDB) under `%APPDATA%\FontBase`; keys seen include folder, collection
  and favorites names. **Not yet parsed.** T021 spike decides; no importer before it succeeds.

## Character map
- `ttf-parser` (already used) lists the characters; egui draws only visible rows (`show_rows`).

## Support QR
- A PNG generated once at development time and embedded; no QR library in the app.
