//! The "Characters" tab: every character of the chosen style in named groups, drawn in its own
//! font. A click copies one.
//!
//! The characters are read from the font file's Unicode cmap subtables at most once per
//! face and then cached, so the file is not read every frame.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, FontFamily, FontId, Rect, RichText, Sense, Stroke};
use ttf_parser as ttp;

use crate::reel_draw::{baseline, lay_out};
use crate::samples;
use crate::scan::Face;
use crate::theme::{self, color, radius, size, space};

/// The narrowest a cell gets; they stretch to fill the row.
const CELL: f32 = 44.0;
const GAP: f32 = 4.0;
/// Size of the character drawn inside a cell.
const GLYPH: f32 = 22.0;
/// A group's name with the room around it.
const HEAD: f32 = 40.0;

/// A named group of characters.
type Group = (String, Vec<char>);

/// The characters of the faces looked at, and the one copied last.
#[derive(Default)]
pub struct Charmap {
    cache: HashMap<(PathBuf, u32), Arc<Vec<Group>>>,
    copied: Option<char>,
}

const ARABIC: usize = samples::ARABIC.trailing_zeros() as usize;

/// An Arabic mark that sits on a letter; some of them count as alphabetic.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6ED}')
}

/// Where a character goes: an order and a name.
fn group_of(c: char) -> (usize, &'static str) {
    match c {
        'A'..='Z' => (0, "Capitals"),
        'a'..='z' => (1, "Small letters"),
        '٠'..='٩' | '۰'..='۹' => (4, "Arabic digits"),
        // Joined shapes and rare additions, after the letters people look for.
        '\u{750}'..='\u{77F}' | '\u{8A0}'..='\u{8FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}' => (5, "More Arabic"),
        _ if c.is_ascii() || !c.is_alphabetic() && c < '\u{300}' || ('\u{2000}'..'\u{2C00}').contains(&c) => (2, "Digits and symbols"),
        _ => match samples::script_index(c) {
            Some(0) => (6, "Accented letters"),
            Some(ARABIC) if c.is_alphabetic() && !is_mark(c) => (3, "Arabic"),
            // Marks and punctuation.
            Some(ARABIC) => (5, "More Arabic"),
            Some(s) => (10 + s, samples::script_label(s as u8)),
            None => (99, "Other characters"),
        },
    }
}

/// The characters in groups, those of script `first` before the rest.
fn groups(chars: &[char], first: u8) -> Vec<Group> {
    let mut all: Vec<(usize, Group)> = Vec::new();
    for &c in chars {
        let (order, name) = group_of(c);
        let order = match order {
            3..=4 if first as usize == ARABIC => order,
            o if first != 0 && o == 10 + first as usize => o,
            o => o + 100,
        };
        match all.iter_mut().find(|(o, _)| *o == order) {
            Some((_, (_, list))) => list.push(c),
            None => all.push((order, (name.to_owned(), vec![c]))),
        }
    }
    all.sort_by_key(|(o, _)| *o);
    all.into_iter().map(|(_, g)| g).collect()
}

impl Charmap {
    /// Draws the characters of `face`; returns one that was copied just now.
    pub fn show(&mut self, ui: &mut egui::Ui, area: egui::ScrollArea, face: &Face, first: u8, font: &FontFamily, wght: Option<u16>) -> Option<char> {
        let groups = self.cache.entry((face.path.clone(), face.index)).or_insert_with(|| Arc::new(groups(&list_chars(&face.path, face.index), first))).clone();
        if groups.is_empty() {
            ui.add_space(space::M);
            ui.label(RichText::new("This font has no characters to show").color(color::ink_muted()));
            return None;
        }
        let mut copied = None;
        area.show_viewport(ui, |ui, view| {
            let width = ui.available_width() - space::S;
            let columns = ((width + GAP) / (CELL + GAP)).floor().max(1.0) as usize;
            let cell = (width + GAP) / columns as f32 - GAP;
            let height = |g: &Group| HEAD + g.1.len().div_ceil(columns) as f32 * (CELL + GAP);
            ui.set_height(groups.iter().map(height).sum::<f32>() + space::M);
            let start = ui.max_rect().min;
            let mut y = 0.0;
            // Only what is on screen is drawn: some fonts have tens of thousands.
            for group in groups.iter() {
                let top = y;
                y += height(group);
                if y < view.min.y || top > view.max.y {
                    continue;
                }
                let head = start + egui::vec2(0.0, top + HEAD - 18.0);
                ui.painter().text(head, egui::Align2::LEFT_CENTER, &group.0, FontId::new(size::BODY, theme::medium()), color::ink_dim());
                let row = |y: f32| ((y - top - HEAD) / (CELL + GAP)).max(0.0);
                let (from, to) = (row(view.min.y).floor() as usize * columns, row(view.max.y).ceil() as usize * columns);
                for (n, &c) in group.1.iter().enumerate().take(to).skip(from) {
                    let at = egui::vec2((n % columns) as f32 * (cell + GAP), top + HEAD + (n / columns) as f32 * (CELL + GAP));
                    if self.cell(ui, Rect::from_min_size(start + at, egui::vec2(cell, CELL)), c, font, wght) {
                        copied = Some(c);
                    }
                }
            }
        });
        if let Some(c) = copied {
            ui.ctx().copy_text(c.to_string());
            self.copied = copied;
        }
        copied
    }

    /// One character; true when it was clicked.
    fn cell(&self, ui: &egui::Ui, rect: Rect, c: char, font: &FontFamily, wght: Option<u16>) -> bool {
        let resp = ui.interact(rect, ui.scope_id().with(("cell", c)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let hint = || format!("Copy {c}, U+{:04X}", c as u32);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint()));
        let done = self.copied == Some(c);
        let fill = if done || resp.hovered() { color::selected() } else { color::card() };
        let line = if done || resp.has_focus() { color::accent() } else { color::canvas_line() };
        ui.painter().rect(rect, radius::CONTROL, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        let galley = lay_out(ui.ctx(), &c.to_string(), font, wght, GLYPH);
        // All on one line, moved only when a tall or deep letter would leave the cell.
        let (ink, base) = (galley.mesh_bounds, baseline(&galley));
        let least = rect.top() + 4.0 - ink.top();
        let most = rect.bottom() - 4.0 - ink.bottom();
        let y = (rect.center().y + GLYPH * 0.32 - base).min(most).max(least);
        let at = egui::pos2(rect.center().x - ink.center().x, y);
        ui.painter_at(rect.intersect(ui.clip_rect())).galley(at, galley, color::ink());
        resp.on_hover_ui(|ui| {
            ui.label(hint());
        })
        .clicked()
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

    #[test]
    fn characters_are_grouped_with_the_fonts_own_script_first() {
        let chars: Vec<char> = "1Aaeéابطُ٣ﻻЖ€".chars().collect();
        let names = |first| groups(&chars, first).into_iter().map(|g| g.0).collect::<Vec<_>>();
        assert_eq!(names(4), ["Arabic", "Arabic digits", "Capitals", "Small letters", "Digits and symbols", "More Arabic", "Accented letters", "Cyrillic"]);
        assert_eq!(names(0)[..5], ["Capitals", "Small letters", "Digits and symbols", "Arabic", "Arabic digits"]);
        assert_eq!(names(5)[0], "Cyrillic");
        let all: usize = groups(&chars, 0).iter().map(|g| g.1.len()).sum();
        assert_eq!(all, chars.len(), "none is lost");
    }
}
