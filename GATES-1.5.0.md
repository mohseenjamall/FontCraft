# Gates: 1.5.0

- Baseline (bd12979): `cargo test` 139 passed; binary 7,689,216 bytes.
- Character map: 141 passed, 4 ignored; binary 7720960 bytes (old budget 7,707,034).
  Screenshot checked: Arial, dark. Not checked: click to copy, keyboard, CJK font, light theme, bench.
- Size trial (zip, sevenz-rust2, unrar, tray-icon): 8706048 bytes, no new DLL. New budget 9,000,000 approved 2026-12-08. macOS/Linux build not checked.
- Archives (T012-T015): 156 passed, 4 ignored; binary 8606208 bytes. Review fixed: `:` in entry names escaped the folder, size limit checked after reading, 7z skipped entries not drained, second drop lost the first. Not checked: real drag and drop, rar with fonts, macOS/Linux.
- Tray (T004, T006-T011): 158 passed, 4 ignored; binary 8832000 bytes; RAM same as baseline (101-104 MB); 0 CPU hidden. Checked by script: X hides, second launch shows, --hidden. Not checked: tray clicks/menu, pinning (T005), update restart, installer (no ISCC here). Single instance is per version, so a newer download is not blocked.
- Support window (T019-T020): 158 passed; binary about 8.85 MB; QR decoded to the owner link by zxing; screenshot dark. Not checked: owner scan, the three buttons, light theme.
