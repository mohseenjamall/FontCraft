# Plan: My collections (1.5.0)

Spec: `docs/superpowers/specs/2026-12-04-my-collections-design.md`. Branch: `release/1.5.0` (currently equal to `main`).

## Global constraints
- No new dependency. Binary <= 7.35 MiB (today 7,607,808 bytes, about 97 KiB of room): check after every task.
- Working set <= 110 MB in list view. Ready time: 2.31 s measured on 1.4.0 against a 2.2 s budget; 1.0.0 and 1.1.0 measure the same on this machine now. **Proposed, needs the owner's OK:** compare with 1.4.0 in the same session, at most +5%.
- UI strings in English, sentence case. Colours only from `theme`. New code goes in `src/my_collections.rs` (like `added.rs`), not into `app.rs`.
- Tests never touch the real app data folder.
- Gates per task: `cargo test`, `node scripts/build-no-warnings.mjs`, `node scripts/check-imports.mjs target/release/fontcraft.exe`.
- No push, PR or release without the owner's OK.

## Task 1: model and storage (`src/my_collections.rs`, `main.rs` adds `mod my_collections;`)

```rust
pub struct Group { pub name: String, pub families: BTreeSet<String> } // family names, lowercased
pub struct Mine { pub groups: Vec<Group>, path: PathBuf, read_only: bool }
impl Mine {
    pub fn load(path: PathBuf) -> Self;            // missing file = empty; unreadable = empty + read_only
    pub fn save(&self) -> Result<(), String>;      // write "<path>.tmp", then rename over path
    pub fn create(&mut self, name: &str) -> Result<usize, String>;
    pub fn rename(&mut self, i: usize, name: &str) -> Result<(), String>;
    pub fn delete(&mut self, i: usize);
    pub fn toggle_member(&mut self, i: usize, family: &str);
    pub fn contains(&self, i: usize, family: &str) -> bool;
}
```
- File format: one `collection<TAB>family` per line; `collection<TAB>` keeps an empty collection. UTF-8, order of creation kept.
- Names: trimmed, control characters removed; empty or duplicate (ignoring case) is an error with a message for the UI.
- `save` returns an error when `read_only`: "collections.tsv can't be read, so it was left untouched". An empty path (tests) saves nothing.
- Path: `platform::app_data_dir().join("collections.tsv")`.

Tests first (watch them fail): round trip with an Arabic name and an empty collection; missing file; invalid UTF-8 file stays byte for byte after a save attempt; duplicate and empty names; tab and newline stripped; membership ignores case.

Commit: `feat: store the person's own collections`

## Task 2: filtering (`app.rs`, small edits)
- `FontApp` gets `pub(crate) mine: Mine` and `pub(crate) my: Option<usize>`; set both in `new` and `for_test`.
- `set_collection(Some)` and `set_source(Some)` clear `my`; new `set_my(Option<usize>)` clears `source` and `collection`.
- `visible()` also requires `my.is_none_or(|i| mine.contains(i, &f.name))`.
- "All fonts" is selected only when `source`, `collection` and `my` are all `None`.
- `empty_text()`: for an empty collection, "This collection is empty. Right-click a font to add it." (the search and preview-text messages keep priority).

Tests: filter by collection; the three choices exclude each other; bulk plan over a collection covers only its families; a saved family that is not installed changes neither count nor list.

Commit: `feat: filter the library by an own collection`

## Task 3: sidebar (`my_collections.rs` as `impl FontApp`, one call from `sidebar()`)
- Section label "My collections", one `sidebar_row` per group (count = families present now, computed in `refresh_counts`, not every frame), ghost button "New collection".
- New and rename: inline text field with focus; Enter saves, Esc cancels; the error shows under the field.
- Row context menu: "Rename", "Delete". Delete asks inline: "Delete <name>? Your fonts stay." with "Delete" and "Cancel".
- Deleting repairs `my` (cleared, or shifted down), as `drop_source` does for folders. Test that.
- A save error goes to `notice`.
- `sidebar_row` becomes `pub(crate)`.

Commit: `feat: create, rename and delete collections in the sidebar`

## Task 4: adding fonts
- `collection_menu(ui, family)`: a checkbox per group, then "New collection…" (creates and adds in one step).
- Use it from `row.context_menu`, `card` `context_menu`, and an "Add to collection" menu button in `details()`.
- Removing the last shown family from the chosen collection leaves the empty message, no panic.

Tests: toggling adds then removes and the count follows. Keyboard path: the details button must be reachable without a mouse.

Commit: `feat: add fonts to collections`

## Task 5: evidence
- `--collection <name>` in `main.rs` falls back to an own collection when the name is not a built-in one.
- Screenshots with `APPDATA` pointed at a temp folder: sidebar, empty collection, details menu; light and dark; 1280x800 and 720x480; an Arabic collection name.
- By hand: right-click menus, rename, delete, restart keeps everything, bulk Turn on / off on a collection.
- `bench.ps1` in list view; write `GATES-my-collections.md` with the numbers and what was not checked.

Commit: `docs: my collections gates evidence`

## Review focus
Data loss (unreadable or half-written file); indexes after delete; long or Arabic names in a 200 px sidebar; menu clicks not also toggling the switch or selecting the card; typing in a name field not reaching other shortcuts.

## Risks
| Risk | Level | Answer |
|---|---|---|
| Binary budget (97 KiB left for all of 1.5.0) | high | measure per task; ask before raising |
| Right-click is easy to miss | medium | the details button does the same; the empty message says it |
| Two copies of FontCraft open overwrite each other's file | low | accepted, last save wins |

## Not in this plan
Release steps (version, What's new, README, site, numbered notes, winget manifest) happen once for 1.5.0 after the other parts: character map, variable and OpenType spike, duplicates, validate, licence info. Each gets its own spec and plan.
