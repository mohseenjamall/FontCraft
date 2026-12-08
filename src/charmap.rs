//! The "Characters" tab: every character of the selected style, drawn in its own font,
//! click a cell to copy it to the clipboard.
//!
//! The character list is read from the font file's Unicode cmap subtables at most once per
//! face and then cached, so the file is not re-read every frame.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{self, FontId, RichText};
use ttf_parser as ttp;

use crate::fonts::FontLoader;
use crate::scan::Face;
use crate::theme::{self, color, radius};

/// Size of one character cell, square.
const CELL: f32 = 40.0;
/// Size of the character drawn inside a cell.
const GLYPH: f32 = 26.0;

/// A cached list of a face's characters, plus the last "Copied …" feedback message.
pub struct Charmap {
    cache: HashMap<(PathBuf, u32), Vec<char>>,
    /// The last "Copied X  U+XXXX" message, shown until a different cell is copied.
    copied: Option<String>,
}

impl Charmap {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            copied: None,
        }
    }

    /// Characters of `path`/`index`, read from disk at most once.
    pub fn chars(&mut self, path: &Path, index: u32) -> &Vec<char> {
        self.cache
            .entry((path.to_path_buf(), index))
            .or_insert_with(|| list_chars(path, index))
    }

    /// The last "Copied …" message, if any.
    pub fn copied(&self) -> Option<&str> {
        self.copied.as_deref()
    }

    /// Record that `ch` was copied, so the tab shows "Copied …" feedback.
    pub fn set_copied(&mut self, ch: char) {
        self.copied = Some(format!("Copied {}  U+{:04X}", ch, ch as u32));
    }
}

/// Every character of the face: sorted, deduplicated, only ones that have a glyph (not
/// `.notdef` / glyph id 0), control and whitespace characters skipped.
pub fn list_chars(path: &Path, index: u32) -> Vec<char> {
    let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
    let Ok(face) = ttp::Face::parse(&bytes, index) else { return Vec::new() };
    let Some(cmap) = face.tables().cmap else { return Vec::new() };

    let mut out: Vec<char> = Vec::new();
    for subtable in cmap.subtables {
        if !subtable.is_unicode() {
            continue;
        }
        subtable.codepoints(|cp| {
            let Some(ch) = char::from_u32(cp) else { return };
            if ch.is_control() || ch.is_whitespace() {
                return;
            }
            // Only keep characters the font can actually draw (glyph id 0 = .notdef).
            if face.glyph_index(ch).is_some_and(|g| g.0 != 0) {
                out.push(ch);
            }
        });
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Draws the Characters tab for the selected style of a family.
pub fn characters_tab(
    ui: &mut egui::Ui,
    faces: &[Face],
    selected_face: usize,
    loader: &mut FontLoader,
    charmap: &mut Charmap,
    ctx: &egui::Context,
) {
    let face = &faces[selected_face.min(faces.len().saturating_sub(1))];
    let family = loader.family(face);

    let Some(family) = family else {
        ui.label(RichText::new("Loading font…").color(color::ink_muted()));
        return;
    };

    // Clone out of the cache so the rest of this frame can borrow `charmap` mutably
    // (for the "Copied" feedback) while still only reading the font file once.
    let chars = charmap.chars(&face.path, face.index).clone();

    if let Some(msg) = charmap.copied() {
        ui.label(RichText::new(msg).size(theme::size::SECONDARY).color(color::accent()));
        ui.add_space(theme::space::S);
    }

    if chars.is_empty() {
        ui.label(RichText::new("No characters").color(color::ink_muted()));
        return;
    }

    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    // Columns first: show_rows counts rows of cells, not characters. 12 px is left for the scroll bar.
    let columns = ((ui.available_width() - 12.0) / CELL).floor().max(1.0) as usize;
    let rows = chars.len().div_ceil(columns);
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, CELL, rows, |ui, range| {
        for row in range {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(columns as f32 * CELL, CELL), egui::Sense::hover());
            for (n, &ch) in chars.iter().skip(row * columns).take(columns).enumerate() {
                let min = rect.min + egui::vec2(n as f32 * CELL, 0.0);
                draw_cell(ui, ctx, egui::Rect::from_min_size(min, egui::Vec2::splat(CELL)), ch, &family, charmap);
            }
        }
    });
}

/// One character cell: a focusable, clickable square showing `ch` in the face's own font.
fn draw_cell(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cell: egui::Rect,
    ch: char,
    family: &egui::FontFamily,
    charmap: &mut Charmap,
) {
    let id = ui.scope_id().with(("cell", ch as u32));
    let response = ui.interact(cell, id, egui::Sense::click());
    let painter = ui.painter();

    let focused = response.has_focus();
    let hovered = response.hovered();
    let fill = if response.is_pointer_button_down_on() {
        color::selected()
    } else if focused || hovered {
        color::canvas_hover()
    } else {
        color::card()
    };
    painter.rect(
        cell,
        radius::CONTROL,
        fill,
        egui::Stroke::new(1.0, color::canvas_line()),
        egui::StrokeKind::Inside,
    );

    let font = FontId::new(GLYPH, family.clone());
    let galley = painter.layout_no_wrap(ch.to_string(), font, color::ink());
    painter.galley(cell.center() - galley.size() / 2.0, galley, color::ink());

    let clicked = response.clicked();
    response
        .on_hover_text(format!("U+{:04X}", ch as u32))
        .on_hover_cursor(egui::CursorIcon::PointingHand);

    if clicked {
        ctx.copy_text(ch.to_string());
        charmap.set_copied(ch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn lists_characters_of_a_system_font() {
        let (_, dir) = crate::scan::system_folders().into_iter().next().expect("windows fonts folder");
        let chars = list_chars(&dir.join("arial.ttf"), 0);
        assert!(!chars.is_empty(), "arial.ttf should list characters");
        // Sorted.
        let mut sorted = chars.clone();
        sorted.sort();
        assert_eq!(chars, sorted);
        // No duplicates.
        assert_eq!(chars.iter().collect::<std::collections::HashSet<_>>().len(), chars.len());
        // No control or whitespace characters.
        assert!(!chars.iter().any(|c| c.is_control() || c.is_whitespace()));
        // A basic Latin letter that Arial certainly has.
        assert!(chars.contains(&'A'));
    }

    #[test]
    fn unreadable_file_gives_empty_list() {
        assert!(list_chars(Path::new("/nonexistent/does-not-exist.ttf"), 0).is_empty());
    }
}
