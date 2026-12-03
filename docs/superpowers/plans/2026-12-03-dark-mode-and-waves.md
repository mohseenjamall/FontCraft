# Dark mode, grid preview, then the roadmap waves

> **For agentic workers:** tasks are delegated one brief at a time to OpenCode; the orchestrator reviews the diff, runs the gates and commits.

**Goal:** follow the system light/dark theme and draw the preview text in grid cards (1.4); then collections and character map (1.5), variable/OpenType (1.6), housekeeping (1.7).

**Spec:** `docs/superpowers/specs/2026-11-24-dark-mode-and-grid-preview-design.md`, `docs/superpowers/specs/2026-11-24-feature-roadmap-design.md`. Approved by the owner in chat 2026-12-03. Version numbers shift by one because dark mode takes the next release (orchestrator's call).

## Global constraints

- ready <= 2.2 s, list view working set <= 110 MB, binary <= 7.35 MiB (`bench.ps1`). The binary is at 7.324 MiB: about 27 KiB of room.
- No new dependency. Only `src/theme.rs` holds raw RGB. UI strings in English. Everything stays free.
- Text and controls >= 4.5:1 contrast in both themes. Light looks exactly as today.
- Gates: `cargo test`, `node scripts/build-no-warnings.mjs`, `node scripts/check-imports.mjs` (check each script's usage first).
- No push, PR or release without the owner's OK.

## Review focus

1. Theme changes while running: every surface follows, none stays paper-white.
2. White-on-fill and cobalt-as-text spots (banners, links, switch knob) stay readable in dark.
3. Long or Arabic preview text in a card: wraps, clips inside the card, never covers the switch's click target.
4. Empty or whitespace-only preview text in the grid shows the card glyph as today.
5. A font lacking the typed letters is dimmed in the grid as in the list.

## Part A: dark mode and grid preview

### Task 1: palette behind the same names (`theme.rs`, `app.rs`, `widgets.rs`)
- `theme::Palette` struct with consts `LIGHT` and `DARK`; fields `paper, card, selected, canvas_hover, canvas_line, ink, ink_dim, ink_muted, accent, danger`.
- `color::paper() ... color::accent(), color::danger()` read `DARK_THEME: AtomicBool`; the old `PAPER..DANGER` consts for those roles are deleted. `COBALT*` stay consts for fills with white text; cobalt used as text, link or section title becomes `color::accent()`.
- `theme::sync(ctx)` stores `ctx.theme() == Theme::Dark`; called first in `FontApp::ui`.
- `theme::apply` sets the paper visuals separately for `Theme::Light` and `Theme::Dark`.
- DARK values: paper #14161A, card #1C1F26, selected #22305A, canvas_hover #1F232C, canvas_line #2A2D33, ink #E8EAEE, ink_dim #A3A8B1, ink_muted #8A909A (spec's #7B818B is under 4.5:1 on card), accent #8CA0FF (spec's #6A85FF is under 4.5:1 on selected), danger #F0786C.
- Tests: LIGHT equals today's values; contrast pairs run over both palettes.
- `--theme light|dark` in `main.rs` (`ctx.set_theme`), for screenshots.

### Task 2: preview text in grid cards (`app.rs`)
- Header shows preview box and size slider in both views.
- Non-empty (trimmed) preview text: the card draws it wrapped to the card width minus 2×S, size `min(size, 36)`, clipped above the footer line, colour and fallback from `pick_font`. Empty: glyph as today.
- A pure helper `card_preview(text) -> Option<&str>` with a test (empty, spaces, text).

### Task 3: evidence (orchestrator)
Screenshots of list, grid, details, banner at 1280x800 and 720x480 in both themes; `bench.ps1`; `GATES-dark-mode.md`; `assets/whats-new.md` at release time only.

## Part B: waves (each gets its own short spec and plan)

Owner's decision 2026-12-03: 1.4.0 ships dark mode, grid preview and the new icon. All the features below ship together as **one release, 1.5.0**, on branch `release/1.5.0`; this replaces the 1.5 / 1.6 / 1.7 numbers in the table.

| Release | Tasks | New or changed files |
|---|---|---|
| 1.5 collections | name→families store (plain file beside `folders.txt`); sidebar "My collections" with create, rename, delete; add/remove from a family's menu | `src/tags.rs` (new), `store.rs`, `app.rs` |
| 1.5 character map | read the selected face's cmap; virtualized grid in the details panel; click copies | `src/charmap.rs` (new), `app.rs` |
| 1.6 spike | one day: can variable axes and OpenType features be drawn within the size budget? go / no-go to the owner | throwaway branch |
| 1.7 housekeeping | duplicates, validate, licence info, all from the existing scan pass | `scan.rs`, new view module |

`app.rs` is 1656 lines: new features go in new modules, not into it.
