# Gates: dark mode and grid preview (2026-12-03, Windows)

- `cargo test`: 111 passed, 4 ignored.
- Release build: 0 warnings; no C runtime DLL; binary 7,689,728 bytes (7.33 MiB, budget 7.35).
- Clippy `--all-targets`: 35 warning lines before and after.
- Screenshots looked at: dark list + details, dark grid with Arabic and English text, dark What's new at 720x480, light grid.
- Grid cards draw whole lines only; a tall face shows fewer lines.

Not done: `bench.ps1` (startup time and memory); switching the OS theme while the app runs; light list/details screenshots; macOS and Linux.
