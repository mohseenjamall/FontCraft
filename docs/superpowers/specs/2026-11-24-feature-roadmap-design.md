# Feature roadmap: close the free-tier gap with FontBase without losing the speed

Date: 2026-11-24. Status: draft for the owner's approval. Source: owner brainstorm in chat; competitor facts from FontBase's own pages, Apple's Font Book guide and FontLab's site (marketing material, not tested).

## Intent and why

People should leave FontBase for FontCraft because it is far faster (about 4x start, 7x less memory, see `EVALUATION.md`) and **completely free: no account, no paid tier, no server**. Every feature added must keep both claims true.

## Competitor features and where we stand

| Feature | FontBase | Font Book (macOS) | FontLab | FontCraft 1.3 |
|---|---|---|---|---|
| Your own collections and tags | free | free, plus Smart Collections | no | built-in ones only |
| Character map, copy a glyph | free | yes | yes | no |
| OpenType features playground | yes | no | yes | no |
| Variable-font sliders | unconfirmed | no | yes | no |
| Duplicates finder | no | yes | no | no |
| Validate broken fonts | no | yes | no | no |
| License info from the file | paid (teams) | no | no | no |
| Google Fonts built in | yes | no | no | no |
| Auto-activate for Adobe files | paid (Awesome) | no | no | no |
| Cloud sync, teams | paid | no | no | no |
| Font editing, batch convert | no | no | yes | no |

## Goals

Three releases, each shipped only after it passes the speed gate:

- **Wave 1 (1.4): organise and inspect.** Your own collections and tags (sidebar group "My collections", add and remove from a family's menu, filter by tag; saved in a small file next to `folders.txt`). Character map for the selected family (only that face's glyph table is read, drawn virtualised, click copies the character).
- **Wave 2 (1.5): variable and OpenType.** Sliders for every axis of a variable font, and OpenType feature switches (ligatures, stylistic sets, numerals) in the preview. **Starts with a spike** (see Constraints); either half may be dropped if it fails the gate.
- **Wave 3 (1.6): the housekeeping FontBase and Font Book charge for or lack.** Duplicates finder (same family and style in two sources, resolved by turning one off), validate (flag files that fail to parse or lack a name table), licence info read from the file (name ids 13 and 14, OS/2 embedding flags).

## Speed gate (applies to every wave)

Run `bench.ps1` before release. Release only if: ready <= 2.2 s, working set <= 110 MB, binary <= 7.35 MiB, typing latency unchanged. A wave that breaks a number changes the design or drops the feature; raising a budget needs the owner's approval. Nothing new loads at startup except reading a small settings file; everything else loads when its panel opens.

## Non-goals

- Cloud sync, accounts, teams, telemetry (they need a server or contradict "free, no account").
- Font editing or batch conversion (FontLab's job).
- Google Fonts built in: needs network and downloads, weakens "works offline". Revisit as opt-in after wave 3.
- Auto-activation for Adobe files: needs Adobe-specific hooks, high effort. Revisit later.

## Anti-goals

- Becoming "faster than FontBase" on paper only: any feature that makes the first screen slower fails, even if it works.
- A "free" claim with an asterisk.

## Constraints

- Existing code: `collections.rs` holds fixed filters over `Family` (one active at a time); user collections and tags need a stored set of family names beside it, saved like `store.rs` does (plain files in `app_data_dir`). `scan.rs` already reads each face once on 8 threads; duplicates and validate should reuse that pass, not rescan.
- **Biggest technical risk:** egui draws text without a shaper and, as far as I know, without variable-font axes. Sliders and OpenType features may need a text-shaping library (rustybuzz) and custom glyph drawing, which costs binary size against the 7.35 MiB budget. `vendor/epaint` is already patched, so this is checked in a one-day spike at the start of wave 2, with a go or no-go on size.
- No new dependency in wave 1 or 3 unless the gate allows it.
- Each wave gets its own design spec and `GATES-*.md`, as the existing features did.

## Approaches

1. All free FontBase features in one release: rejected, one big release hides speed regressions.
2. **Waves with a speed gate (chosen by the owner).** Small releases, `bench.ps1` as guard.
3. Lead with FontBase's paid features (Google Fonts, Adobe auto-activation): rejected for now, they are the hardest and weaken offline use.

## Pricing (open, owner decides)

Charging for a feature contradicts "completely free", which is the stated edge. My recommendation: **keep every feature free**, and add an optional "Support FontCraft" link (pay what you want, unlocks nothing). If a real price is wanted later, charge a one-time symbolic amount only for a feature FontBase itself charges for (Adobe auto-activation is the natural one, after wave 3), and change the site wording to "free core". Payments and licence keys need a store (Gumroad or Lemon Squeezy), and offline keys are easy to share, so expect small revenue.

## Left to the builder

Wave-by-wave specs and plans; storage file format for collections and tags; character map layout; which OpenType features to show first.
