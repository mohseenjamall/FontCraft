//! What stands in place of the fonts when there are none to show: a word set like a page of a
//! type specimen, why the list is empty, and a way out. While the fonts are still being found,
//! outlines of cards and rows stand in for them.
use eframe::egui::{self, FontId, Rect, RichText, Stroke};

use crate::app::FontApp;
use crate::collections::Collection;
use crate::samples;
use crate::theme::{self, color, radius, size, space};
use crate::widgets;

/// The height of Archivo's capitals, as a share of its size.
const CAPITALS: f32 = 0.686;

/// A way out of an empty list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    ShowAll,
    SearchAll,
    ClearSearch,
    ClearText,
}

impl Way {
    fn label(self) -> &'static str {
        match self {
            Self::ShowAll => "Show all fonts",
            Self::SearchAll => "Search all fonts",
            Self::ClearSearch => "Clear search",
            Self::ClearText => "Clear preview text",
        }
    }
}

/// Why nothing is shown.
#[derive(Debug, PartialEq)]
pub(crate) struct Blank {
    /// Set large, for the eye only.
    word: String,
    /// Stands in for `word` when the interface font can't write it.
    plain: String,
    title: String,
    note: &'static str,
    ways: Vec<Way>,
}

impl FontApp {
    /// Why the list is empty and what to do about it; the first reason that fits wins.
    pub(crate) fn blank(&self) -> Blank {
        let blank = |word: &str, title: String, note, ways: &[Way]| Blank { word: word.to_owned(), plain: word.to_owned(), title, note, ways: ways.to_vec() };
        let group = self.group_name();
        let everywhere = self.my.is_none() && self.source.is_none() && self.collection.is_none();
        let need = self.text_need();
        let none_have = !self.families.iter().any(|f| f.scripts & need == need);
        if need != 0 && (none_have || !self.matching(0).is_empty()) {
            let letters = samples::script_names(need);
            let whose = if none_have { "None of your fonts" } else { "No fonts here" };
            let typed = self.text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
            let blank = blank(typed.trim(), format!("{whose} have {letters} letters"), "Your preview text needs them.", &[Way::ClearText]);
            return Blank { plain: letters, ..blank };
        }
        let search = self.search.trim();
        if !search.is_empty() {
            let place = if everywhere { String::new() } else { format!(" in {group}") };
            let title = format!("No fonts match \u{201C}{search}\u{201D}{place}");
            return if everywhere && self.chip.is_none() {
                blank(search, title, "Check the spelling, or clear the search.", &[Way::ClearSearch])
            } else {
                blank(search, title, "Try all your fonts instead.", &[Way::SearchAll, Way::ClearSearch])
            };
        }
        if self.empty_collection() {
            return blank(&group, format!("Nothing in {group} yet"), "Right-click any font and choose Add to collection.", &[Way::ShowAll]);
        }
        match self.chip {
            Some(Collection::Variable) => blank("Variable", "No variable fonts here".into(), "They\u{2019}re the ones with adjustable weight or width.", &[Way::ShowAll]),
            Some(Collection::ManyWeights) => blank("4+ weights", "No fonts with 4 or more weights here".into(), "", &[Way::ShowAll]),
            Some(c) => blank(c.label(), format!("No {} fonts here", c.label()), "", &[Way::ShowAll]),
            None if self.collection == Some(Collection::TurnedOn) => {
                blank("Off", "No fonts are on".into(), "Turn one on with its switch and your apps can use it.", &[Way::ShowAll])
            }
            None if everywhere => blank("Aa", "No fonts here".into(), "", &[]),
            None => blank(&group, format!("No fonts in {group}"), "", &[Way::ShowAll]),
        }
    }

    /// An own collection with nothing in it is chosen.
    fn empty_collection(&self) -> bool {
        self.my.and_then(|i| self.mine.groups.get(i)).is_some_and(|g| g.families.is_empty())
    }

    /// Fonts are still being found, so an empty list may fill by itself.
    pub(crate) fn finding(&self) -> bool {
        !self.scan_done && !self.empty_collection()
    }

    /// How many places a list of `n` fonts has: more than fonts while they are being found.
    pub(crate) fn places(&self, n: usize) -> usize {
        if self.finding() { (n + 3).max(12) } else { n }
    }

    fn take_way(&mut self, way: Way) {
        match way {
            Way::ClearText => self.text.clear(),
            Way::ClearSearch => self.search.clear(),
            Way::ShowAll | Way::SearchAll => {
                self.set_my(None);
                self.set_source(None);
                self.set_collection(None);
                self.chip = None;
                if way == Way::ShowAll {
                    self.search.clear();
                    self.text.clear();
                }
            }
        }
    }

    /// The whole message, in the middle of `area`.
    pub(crate) fn blank_page(&mut self, ui: &mut egui::Ui, area: Rect) {
        let blank = self.blank();
        let low = area.height() < 420.0;
        let (tall, most, gap) = if low { (74.0, 46.0, 14.0) } else { (112.0, 72.0, 26.0) };
        let width = 520.0_f32.min(area.width() - 2.0 * space::L).max(1.0);
        let text = |ui: &egui::Ui, words: &str, font: FontId, tint, room: f32| {
            let mut job = egui::text::LayoutJob::simple(words.to_owned(), font, tint, room);
            job.halign = egui::Align::Center;
            ui.painter().layout_job(job)
        };
        let title = text(ui, &blank.title, FontId::new(size::DETAIL, theme::medium()), color::ink(), width);
        let note = (!blank.note.is_empty()).then(|| text(ui, blank.note, FontId::proportional(size::BODY), color::ink_dim(), width.min(420.0)));
        let height = tall + gap + title.size().y + note.as_ref().map_or(0.0, |n| 6.0 + n.size().y) + if blank.ways.is_empty() { 0.0 } else { space::L + 28.0 };
        let mut y = area.top() + ((area.height() - height) / 2.0).max(0.0);
        specimen(ui, Rect::from_center_size(egui::pos2(area.center().x, y + tall / 2.0), egui::vec2(width, tall)), &blank, most);
        y += tall + gap;
        for (galley, words, font, tint, room) in [
            (Some(title), blank.title.as_str(), FontId::new(size::DETAIL, theme::medium()), color::ink(), width),
            (note, blank.note, FontId::proportional(size::BODY), color::ink_dim(), width.min(420.0)),
        ] {
            let Some(galley) = galley else { continue };
            let rect = Rect::from_min_size(egui::pos2(area.center().x - room / 2.0, y), egui::vec2(room, galley.size().y));
            let label = egui::Label::new(RichText::new(words).font(font).color(tint)).wrap().halign(egui::Align::Center);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Center)), |ui| ui.add(label));
            y += galley.size().y + 6.0;
        }
        // The buttons side by side, centred: their widths are known from the labels.
        let label = FontId::new(size::BODY, theme::medium());
        let wide = |way: &Way| ui.painter().layout_no_wrap(way.label().to_owned(), label.clone(), color::ink()).size().x + 2.0 * space::M;
        let all = blank.ways.iter().map(wide).sum::<f32>() + space::S * blank.ways.len().saturating_sub(1) as f32;
        let row = Rect::from_min_size(egui::pos2(area.center().x - all / 2.0, y + space::L - 6.0), egui::vec2(all + 1.0, 28.0));
        let mut taken = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            for way in &blank.ways {
                if widgets::paper_button(ui, way.label()).clicked() {
                    taken = Some(*way);
                }
            }
        });
        if let Some(way) = taken {
            self.take_way(way);
        }
    }
}

/// The word between a line at the height of its capitals and one it stands on.
fn specimen(ui: &egui::Ui, rect: Rect, blank: &Blank, most: f32) {
    const SIDE: f32 = 46.0;
    let room = (rect.width() - 2.0 * SIDE).max(1.0);
    let writes = |s: &str| ui.ctx().fonts_mut(|f| s.chars().all(|c| c.is_whitespace() || f.has_glyph(&FontId::proportional(most), c)));
    let word = if writes(&blank.word) { &blank.word } else { &blank.plain };
    let line = |points: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(word.clone(), FontId::proportional(points), color::ink());
        job.wrap = egui::text::TextWrapping::truncate_at_width(if points > 20.0 { f32::INFINITY } else { room });
        ui.painter().layout_job(job)
    };
    let full = line(most);
    // A long word is set smaller, then cut.
    let points = (most * (room / full.size().x.max(1.0)).min(1.0)).floor().max(20.0);
    let galley = if points < most { line(points) } else { full };
    let base = (rect.center().y + CAPITALS * points / 2.0).round();
    let accent = color::accent().gamma_multiply(0.5);
    for (y, name) in [((base - CAPITALS * points).round(), "cap"), (base, "base")] {
        ui.painter().hline(rect.x_range(), y, Stroke::new(1.0, accent));
        ui.painter().text(egui::pos2(rect.left(), y + 2.0), egui::Align2::LEFT_TOP, name, FontId::new(10.0, theme::mono()), color::accent().gamma_multiply(0.7));
    }
    let at = egui::pos2(rect.center().x - galley.size().x / 2.0, base - crate::reel_draw::baseline(&galley));
    ui.painter().galley(at, galley, color::ink());
}

/// The outline of a card or row whose font is not found yet.
pub(crate) fn outline(painter: &egui::Painter, rect: Rect) {
    painter.rect(rect, radius::CARD, color::card(), Stroke::new(1.0, color::canvas_line()), egui::StrokeKind::Inside);
    let left = rect.left() + space::L;
    let bar = |top: f32, share: f32, height: f32| {
        let bar = Rect::from_min_size(egui::pos2(left, top), egui::vec2(rect.width() * share, height));
        painter.rect_filled(bar, 4.0, color::canvas_hover());
    };
    let tall = rect.height() > 80.0;
    bar(rect.top() + if tall { 22.0 } else { 14.0 }, 0.62, if tall { 30.0 } else { 14.0 });
    if tall {
        bar(rect.bottom() - 27.0, 0.34, 9.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::*;

    fn app() -> FontApp {
        FontApp::for_test(3, vec![sourced("a.ttf".as_ref(), "Amiri", 3), sourced("b.ttf".as_ref(), "Cairo", 3)])
    }

    #[test]
    fn a_search_that_finds_nothing_offers_a_wider_one_only_inside_a_group() {
        let mut app = app();
        app.search = "Helvetca".into();
        assert_eq!(app.blank().ways, [Way::ClearSearch]);
        assert_eq!(app.blank().title, "No fonts match “Helvetca”");
        app.set_collection(Some(Collection::TurnedOn));
        app.search = "Cairo".into();
        let blank = app.blank();
        assert_eq!((blank.title.as_str(), blank.ways.as_slice()), ("No fonts match “Cairo” in Turned on", [Way::SearchAll, Way::ClearSearch].as_slice()));
        app.take_way(Way::SearchAll);
        assert_eq!((app.visible().len(), app.search.as_str()), (1, "Cairo"));
    }

    #[test]
    fn letters_no_font_has_are_named() {
        let mut app = app();
        app.text = "สวัสดี".into();
        let blank = app.blank();
        assert_eq!((blank.title.as_str(), blank.plain.as_str()), ("None of your fonts have Thai letters", "Thai"));
        app.take_way(blank.ways[0]);
        assert_eq!(app.visible().len(), 2);
    }

    #[test]
    fn a_search_is_blamed_before_the_preview_text() {
        let mut app = app();
        (app.text, app.search) = ("Hello".into(), "zzz".into());
        assert_eq!(app.blank().title, "No fonts match “zzz”");
    }

    #[test]
    fn empty_groups_say_how_to_fill_them() {
        let mut app = app();
        app.set_collection(Some(Collection::TurnedOn));
        assert_eq!(app.blank().title, "No fonts are on");
        let i = app.mine.create("Posters").unwrap();
        app.set_my(Some(i));
        assert_eq!(app.blank().title, "Nothing in Posters yet");
        app.scan_done = false;
        assert!(!app.finding(), "a scan can't fill an own collection that is empty");
        app.take_way(Way::ShowAll);
        assert_eq!((app.visible().len(), app.places(2)), (2, 12));
    }
}
