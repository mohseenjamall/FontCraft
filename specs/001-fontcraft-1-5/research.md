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

## T021 spike: reading FontBase data (2026-12-08, FontBase 2026.7.0)

Source: `%APPDATA%\FontBase\IndexedDB\` (read a copy only).
- `file__0.indexeddb.leveldb`: SSTables (snappy blocks) + log. Data keys start `00 01 01 01`; the value is
  a varint version then a V8 serialized object (`ff 0f`).
- Large values are files in `file__0.indexeddb.blob`: `ff 11 02` + raw snappy of the same V8 format.
- `fontbase_collectionsAll`: `{id: {id, name, type, query: {ids}}}`; built-ins are `type: "default"`,
  Favorites is `type: "favorites"`.
- `fontbase_foldersAll`: `{id: {name, path, type, virtual, parent, fonts}}`; skip `virtual` and
  `webfonts`; paths starting `/` are relative to `fontbase_settings.rootFolder`.
- `fontbase_fontsAll`: `{postScriptName: {fontFamilyName, ...}}`; `fontbase_pathsAll`: `{path: {id, ...}}`.
- Not verified: what `query.ids` holds (the owner has no collections or favorites yet) and how a folder
  outside rootFolder is written. Needs a sample before T022.

**Verified 2026-12-08**: `query.ids` of collections and Favorites are PostScript names. Family names are read from the font files, because FontBase's `fontFamilyName` differs from the name table.
