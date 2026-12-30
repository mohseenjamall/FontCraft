epaint 0.37.0 with emilk/egui pull request #8577 (bidirectional text: shape RTL runs, place rows in
visual order, keep one glyph per char) applied to the `epaint` crate only. The egui half of that
pull request (selection painting) is not applied. Three hunks were merged by hand: the `unicode-bidi`
dependency in Cargo.toml, the `ShapedCluster` import in `text/fonts.rs`, and a `bidi_level` field in
the fontless-cluster `TextRun` in `text/text_layout.rs`. The pull request's new unit test was left out.

Three changes of our own in `text/text_layout.rs`. In `layout_shaped_run`: right to left, a letter and its
marks are always drawn as one bitmap. Without it the tanween of "أهلاً" landed on the first letter in
fonts such as Cairo, Tajawal and Noto Naskh Arabic. `marks_stay_on_their_letter` in `src/cards.rs` checks it.
In `emit_cluster_glyphs`: right to left, a sideways shift from the font moves the letter's picture, not its
origin. Without it the space in "العربي في" vanished in Cairo. `arabic_words_keep_the_space_between_them` checks it.
In `reorder_row_visually`: a letter with no width of its own starts where its neighbor starts. Without it the alef of
"أهلاً" landed on the next letter in Reem Kufi. `an_alef_over_its_lam_stays_there` checks it.

Remove this folder and the `[patch.crates-io]` entry in ../../Cargo.toml once egui ships the change.
