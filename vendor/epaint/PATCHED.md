epaint 0.37.0 with emilk/egui pull request #8577 (bidirectional text: shape RTL runs, place rows in
visual order, keep one glyph per char) applied to the `epaint` crate only. The egui half of that
pull request (selection painting) is not applied. Three hunks were merged by hand: the `unicode-bidi`
dependency in Cargo.toml, the `ShapedCluster` import in `text/fonts.rs`, and a `bidi_level` field in
the fontless-cluster `TextRun` in `text/text_layout.rs`. The pull request's new unit test was left out.

One change of our own, in `layout_shaped_run` (`text/text_layout.rs`): right to left, a letter and its
marks are always drawn as one bitmap. Without it the tanween of "أهلاً" landed on the first letter in
fonts such as Cairo, Tajawal and Noto Naskh Arabic. `marks_stay_on_their_letter` in `src/cards.rs` checks it.

Remove this folder and the `[patch.crates-io]` entry in ../../Cargo.toml once egui ships the change.
