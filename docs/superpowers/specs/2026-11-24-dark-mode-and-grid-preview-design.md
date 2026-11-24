# Dark mode and a text preview in the grid

Date: 2026-11-24. Status: draft for the owner's approval. The owner chose "eye comfort at night" and "follow Windows automatically" in chat.

## Intent and why
People use FontCraft at night. The sidebar and header are already dark, but the working surface (list rows, cards, details panel) is a bright paper, which tires the eyes. The app should follow the system light or dark setting by itself. Separately, the grid shows only a fixed "Aa" on each card, so the preview text people type has no effect there.

## Goals
- The app follows the system theme at start and while it runs (Windows, macOS and Linux report it). Dark = a dark surface; light = today's look, unchanged.
- Every text and control pair stays at or above 4.5:1 contrast in both themes, as the current contrast test enforces for light.
- In the grid, the preview text typed in the header is drawn in each card, in that card's font. The header shows the preview box and size slider again in the grid.
- No cost to speed: startup, memory and binary size stay within the existing budget (ready <= 2.2 s, list view <= 110 MB, binary <= 7.35 MiB).

## Non-goals
No manual light/dark switch (the owner asked for automatic; a setting can come later), no theme for the website, no per-font preview colours, no change to the sidebar and header colours (already dark).

## Anti-goals
Fonts that look wrong on the dark surface (the sample ink must be near-white, not grey, so letterforms read true); a flash of the wrong theme at start; two copies of every colour scattered through `app.rs`.

## Approaches
1. **Runtime palette behind the same token names (chosen).** `theme::color::*` constants become small functions (`color::paper()`, `color::ink()` ...) that return the light or dark value for the current theme. The current theme is read once per frame from `ctx.theme()` (egui 0.37 reports the OS theme and updates on change) into an atomic flag. Call sites change mechanically (about 80 uses in `app.rs` and `widgets.rs`); `theme.rs` stays the only file with raw RGB.
2. Pass a `&Palette` into every drawing function: explicit, but touches every signature in `app.rs`.
3. Lean on egui's built-in dark visuals only: the app paints most surfaces by hand with token colours, so it would not reach them.

## Design
- Dark tokens (my calls, tuned by screenshots): surface near `#14161A` (a step above the sidebar `#15171B` so the two read apart), card `#1C1F26`, selected `#22305A`, hover `#1F232C`, hairline `#2A2D33`, ink `#E8EAEE`, dim `#A3A8B1`, muted `#7B818B`, accent text and links `#6A85FF` (the existing `ACCENT_ON_DARK`), danger lighter (`#F0786C` class). Primary buttons keep a cobalt fill with white text.
- The switch (list and grid) uses the accent fill when on and a muted outline when off in both themes.
- `theme::apply` sets both light and dark egui styles (it already uses `all_styles_mut`), and the per-frame hook sets the flag from `ctx.theme()`.
- Screenshot flag `--theme light|dark` forces a theme for evidence; without it the system decides.
- Grid preview: each card draws the preview text wrapped inside the card and clipped, at the size slider's value capped to 36 px so big sizes still show whole words; an empty preview box shows the "Aa" glyph as today. The glyph and text use the same `pick_font` check, so a font without the glyphs falls back and is marked as today. Only visible cards are drawn (existing virtualization), so cost does not grow with the library.

## Left to the builder
Exact dark values and card text layout after looking at screenshots; the contrast test extended with the dark pairs; a test that each palette function returns different values for light and dark where intended; screenshots of list, grid, details, banner and bulk bar in dark at 1280x800 and 720x480.

## Plan shape
Task 1: palette functions and per-frame theme hook, light unchanged (tests prove light values are identical). Task 2: dark values and contrast tests. Task 3: fix hand-painted spots that assumed light, then screenshots. Task 4: grid preview and header. Task 5: budget and evidence.
