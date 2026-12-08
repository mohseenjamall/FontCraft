# Gates: 1.5.0

- Baseline (bd12979): `cargo test` 139 passed; binary 7,689,216 bytes.
- Character map: 141 passed, 4 ignored; binary 7720960 bytes (old budget 7,707,034).
  Screenshot checked: Arial, dark. Not checked: click to copy, keyboard, CJK font, light theme, bench.
- Size trial (zip, sevenz-rust2, unrar, tray-icon): 8706048 bytes, no new DLL. New budget 9,000,000 approved 2026-12-08. macOS/Linux build not checked.
- Archives (T012-T015): 156 passed, 4 ignored; binary 8606208 bytes. Review fixed: `:` in entry names escaped the folder, size limit checked after reading, 7z skipped entries not drained, second drop lost the first. Not checked: real drag and drop, rar with fonts, macOS/Linux.
