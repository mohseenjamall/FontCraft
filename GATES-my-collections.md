# Gates: my collections (1.5.0, 2026-12-04, Windows)

- `cargo test`: 139 passed, 4 ignored.
- Release build: 0 warnings; no C runtime DLL.
- Binary: 7,690,752 bytes (budget 7,707,034, so about 15.9 KiB left for the rest of 1.5.0).
- `bench.ps1`, list view, 3 runs: idle 0.99 s, working set 104 MB (budget 110), 18 threads.
  Grid view: idle 1.00 s, 107 MB.
- "All fonts drawn": 2.27 to 2.32 s, over the 2.2 s budget. 1.4.0 measured 2.31 s on this machine.
- Screenshots looked at: light list + details at 1280x800, dark with a long Arabic name, dark empty collection at 720x480.
  Found and fixed: a long Arabic name lost its first word in the sidebar.

Not checked: right-click menus, the "Add to collection" menu, naming, rename, delete and bulk on/off by hand;
restart persistence by hand; macOS and Linux. At 720x480 "My collections" is below the sidebar's scroll.
