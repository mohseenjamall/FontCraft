# FontCraft

A fast, native font browser for Windows, macOS and Linux. See every font on your computer, each previewed in its
own typeface, with your own text and size, without a heavy web-based app.

Version 1.6.0

## Features

- **All your fonts in one list.** Shows system fonts, fonts installed for your user, fonts turned on by
  FontBase, and any folders you add, grouped by family.
- **Three views.** **List** and **Grid** show many fonts at once, and **Reel** shows one at a time, set large. **Set as
  default** beside the view switch picks the one FontCraft opens in. A new install opens in the grid.
- **Live preview.** Type your own text in the bar under the fonts and pick a size from 6 to 180 px (starts at 42 px).
  Move the pointer across a card to see the font's other weights.
- **Reel.** Scroll, drag or use the arrow keys to move through your fonts. Press Space to keep one (up to 4), then
  compare them at the same size. On Windows each font can click as it passes; the sound can be turned off.
- **Add single fonts.** Use **+ Add fonts** > **Add files**, or drop files on the window. FontCraft only remembers where they
  are; it never copies, moves or deletes them.
- **Compressed fonts.** Add or drop a `.zip`, `.rar` or `.7z`, or keep one in an added folder, and its fonts
  are unpacked into FontCraft's own data folder. The archive is not changed. Password-protected ones are skipped.
- **Character map.** The **Characters** tab shows every character in a font, in groups; click one to copy it.
- **Import from FontBase** (Windows). Brings over your folders, collections and favorites, after showing you
  what it will add. FontBase is only read. Collections hold whole families, so one favorite style adds its family.
- **Stays ready** (Windows). Closing the window keeps FontCraft by the clock. Quit from the icon's menu, where
  you can also choose **Start with Windows**.
- **Dark mode.** FontCraft follows your system light or dark setting.
- **Right sample for each script.** A font that has no Latin letters shows a sample in its own
  writing system: Chinese, Japanese, Arabic, Hebrew, Devanagari, Thai and others.
- **Family details.** Click a family to see every style, then your text at sizes from 12 to 48 px. A narrow window
  shows the details in place of the fonts.
- **Search and filter** by name or by where the fonts are stored. The filters above the fonts (Arabic, English,
  Variable, 4+ weights) work inside any collection or folder.
- **Sidebar.** Ctrl+B (Cmd+B on a Mac) folds it to a narrow strip of icons.
- **My collections.** Make your own groups with the **+** next to **My collections**. Right-click a font (or use **Add to
  collection** in its details) to put it in or take it out. Right-click a collection to rename or delete it;
  the fonts themselves are never touched. Its switch turns the whole collection on or off, and folders have one too.
  Deleting a collection can be undone.
- **Turn fonts on and off.** Flick the switch on any row or card, in the details panel, or beside a whole collection or
  folder. The **…** menu above the fonts changes every font shown. Turning a group on or off can be undone, and more
  than 50 fonts asks first. It works for fonts from a folder you added, fonts installed for your user, and fonts
  FontBase turned on. Every Windows
  app (Word, Photoshop, Notepad…) sees the change right away, and it lasts after you sign out or
  restart. Turning a font off never deletes its file: FontCraft keeps its exact Windows settings and
  puts them back when you turn it on again. System fonts (in `C:\Windows\Fonts`, installed for every
  user) stay locked and say "Needs admin",
  because changing one needs administrator rights. If one file holds several families, they change together. After you turn
  off a FontBase font, FontBase may still show it as on until you open it there. On macOS, fonts
  FontCraft did not link itself stay locked. On Linux, a running app may need a restart before it
  sees a change.
- **Your folders are remembered.** Folders you add with **+ Add fonts** > **Add folder** come back the next time you
  open FontCraft.
- **Update notice.** Each time FontCraft starts it checks, in the background, whether a newer
  release is on GitHub. If there is one, **Update to <version>** shows at the foot of the sidebar. Click it for a
  card with **Update now** (**Download update** on macOS). Offline or blocked: nothing is shown and
  the app works as usual.
- **Fast.** Fonts are scanned on several threads at once, and only the fonts on screen are loaded.
  About 500 font styles are listed and drawn in around 2 seconds. Compared with FontBase, it is
  ready about 4× sooner and uses about 7× less memory. See [EVALUATION.md](EVALUATION.md) for the
  full speed test (re-run it with `bench.ps1`).

## Install on Windows

Windows 10 or 11, 64-bit.

1. Download `FontCraft-<version>-windows-x64-setup.exe` from the
   [latest release](https://github.com/mohseenjamall/FontCraft/releases/latest).
2. Run it. It installs for your user only (no administrator needed), adds a Start menu shortcut
   (and an optional desktop one) and appears in Settings > Apps. Running a newer setup file
   upgrades in place.

Or skip the installer: the portable `FontCraft-<version>-windows-x64.exe` (or its `.zip`) runs
from wherever you put it, with no install.

When a newer version is out, **Update now** in the sidebar's update card replaces the program where it is
installed, so an installed copy keeps its shortcuts.

## Install on macOS

macOS 11 or later, Apple Silicon or Intel.

1. Download `FontCraft-<version>-macos.dmg` from the
   [latest release](https://github.com/mohseenjamall/FontCraft/releases/latest).
2. Open it and drag **FontCraft** onto **Applications**.
3. Open FontCraft from Applications or Launchpad.

When a newer version is out, **Download update** in the sidebar's update card downloads the new `.dmg`;
install it the same way (replace the old FontCraft when asked).

## Build and run

You need [Rust](https://rustup.rs) installed. On Linux, install the build libraries first:

```sh
sudo apt-get install -y libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libgl1-mesa-dev libgtk-3-dev
```

```sh
cargo build --release
```

Run it:

- **Windows:** `target\release\fontcraft.exe`
- **macOS:** `target/release/fontcraft`
- **Linux:** `target/release/fontcraft`

A downloaded Linux release binary needs `chmod +x FontCraft-*` first.

Check the window without opening it in front of you: `fontcraft --screenshot shot.png`
saves a picture of the window after it has loaded, then closes.

Run the tests with `cargo test`.

## Publishing an update

1. Raise `version` in `Cargo.toml` (for example `1.1.0`) and, in the same change, add a `## 1.1.0` section of 3 to 6
   short bullets to `assets/whats-new.md`. People who update see it as a **What’s new** row at the foot of the sidebar, the first
   time they start the new version. `node scripts/check-whats-new.mjs` (run by CI and the release workflow) fails when the section is missing.
   Then build with `cargo build --release`.
2. On GitHub, create a release whose tag is that version with a `v` in front (`v1.1.0`) and attach
   the program. Pushing a `v*` tag does this for you: `.github/workflows/release.yml` builds
   `FontCraft-<version>-windows-x64-setup.exe` (the installer),
   `FontCraft-<version>-windows-x64.exe` (portable, and its `.zip`),
   `FontCraft-<version>-linux-x64` and
   `FontCraft-<version>-macos.dmg` (one universal app for Apple Silicon and Intel, built by
   `.github/workflows/macos-build.yml`), adds `SHA256SUMS.txt` and creates the release.
3. Windows has no code signing, so installing from a browser shows "Unknown publisher", and Smart App Control on Windows 11 may block it. `winget install` skips the SmartScreen warning but not Smart App Control: after the release exists, run `node scripts/winget-manifest.mjs <version> SHA256SUMS.txt`, copy `packaging/winget/<version>/` to `manifests/m/mohseenjamall/FontCraft/<version>/` in a fork of `microsoft/winget-pkgs` and open a pull request.
4. Every copy of FontCraft that's older shows the update row the next time it starts. Windows and
   Linux replace themselves; macOS opens the new `.dmg` (swapping the program inside a signed app
   would stop it from opening).

### Maintainers: macOS signing

Without these repository secrets the macOS job still builds the `.dmg`, but unsigned, and macOS
blocks it on other Macs. With them it is signed with your Developer ID and notarized by Apple, so
it opens with no warning. Set them once (Settings > Secrets and variables > Actions, or `gh`):

| Secret | What it is |
|---|---|
| `MACOS_CERTIFICATE` | your Developer ID Application certificate as a base64 `.p12` |
| `MACOS_CERTIFICATE_PASSWORD` | the password you gave the `.p12` when exporting it |
| `MACOS_SIGN_IDENTITY` | the full name, e.g. `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` | the Apple ID email of your developer account |
| `APPLE_TEAM_ID` | your 10-character Team ID (developer.apple.com > Membership) |
| `APPLE_APP_PASSWORD` | an app-specific password for notarization |

1. At [developer.apple.com](https://developer.apple.com/account/resources/certificates/list)
   create a **Developer ID Application** certificate and install it in Keychain Access.
2. In Keychain Access, right-click the certificate (with its private key), **Export** it as
   `cert.p12` and choose a password. Then run, on your Mac:

   ```sh
   base64 -i cert.p12 | gh secret set MACOS_CERTIFICATE
   gh secret set MACOS_CERTIFICATE_PASSWORD
   gh secret set MACOS_SIGN_IDENTITY   # paste: Developer ID Application: Your Name (TEAMID)
   ```

   `security find-identity -v -p codesigning` prints the exact identity name.
3. At [appleid.apple.com](https://appleid.apple.com) > Sign-In and Security > App-Specific
   Passwords, create one for "FontCraft notarization", then:

   ```sh
   gh secret set APPLE_ID
   gh secret set APPLE_TEAM_ID
   gh secret set APPLE_APP_PASSWORD
   ```

   Each `gh secret set` asks for the value, so it never lands in your shell history. Delete
   `cert.p12` afterwards.

The check reads `https://github.com/mohseenjamall/FontCraft/releases/latest`, which only works
while the releases are **public**: with a private repository GitHub answers "not found" and no
copy will ever see the update row. To test it without publishing, start FontCraft with the
environment variable `FONTCRAFT_LATEST=v9.9.9`.

## How it's made

Written in Rust with [egui/eframe](https://github.com/emilk/egui) for the window and
[ttf-parser](https://github.com/harfbuzz/ttf-parser) to read font names. `MECHANICS.md` lists the
rules and numbers it follows and where each one came from.

## Not yet

Tags, OpenType feature controls and variable-font sliders.

## License

FontCraft is released under the [MIT license](LICENSE) or the [Apache License 2.0](LICENSE-APACHE), at your choice. `.rar` files are read with UnRAR, under its own license (see
[THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md)). The bundled UI fonts (Archivo, IBM Plex Mono) are under the SIL Open Font License.

## Support

- InstaPay (Egypt): https://ipn.eg/S/mohseenjamall/instapay/7NNkYX
- Buy Me a Coffee: https://buymeacoffee.com/mohseenjamalll
