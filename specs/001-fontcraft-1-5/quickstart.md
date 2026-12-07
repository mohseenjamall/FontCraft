# Checks before calling 1.5.0 done

1. `cargo test`; `cargo build --release` with no warnings.
2. `powershell -ExecutionPolicy Bypass -File bench.ps1`; record binary size.
3. Build the installer; install over 1.4.1 while FontCraft is hidden; uninstall while hidden.
4. Pin both the installed and the portable exe; quit; click each pin.
5. Drop zip, rar, 7z with Arabic names; a password rar; a broken zip.
6. Characters tab on a Latin, an Arabic and a CJK font.
7. Owner scans the support QR with a phone.
8. FontBase import twice; compare counts.
