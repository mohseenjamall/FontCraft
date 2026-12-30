//! The cards of the grid and the rows of the list: the font's own letters first, its name and
//! switch small beside them. Only what is on screen is drawn, and only its fonts load.
use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Galley, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::app::{FontApp, all_active};
use crate::grid::{self, View};
use crate::reel::{regular, stops};
use crate::reel_draw::{MEASURE, lay_out, one_line};
use crate::samples;
use crate::theme::{self, color, radius, size, space};
use crate::widgets;

/// The smallest a sample gets before it is cut or wrapped.
const LEAST: f32 = 14.0;
/// A card whose sample would get smaller than this in one line breaks it over two.
const WRAP_BELOW: f32 = 20.0;
const NAME_H: f32 = 22.0;
const SWITCH_W: f32 = 34.0;
/// "Needs admin", which stands in for the switch.
const LOCK_W: f32 = 66.0;
/// Room beside a list sample, so it never runs under the switch.
const LIST_END: f32 = 92.0;

/// What the cards remember between frames.
#[derive(Default)]
pub struct Cards {
    /// The preview text `inks` was measured for.
    measured: String,
    /// Size of the letters at `MEASURE`, by font, weight and view.
    inks: HashMap<(String, Option<u16>, View), egui::Vec2>,
    place: Place,
}

/// How far the grid or list is scrolled, told by the font at the top, so that font stays there
/// when the size or the view changes.
#[derive(Default)]
struct Place {
    step: f32,
    columns: usize,
    offset: f32,
    /// The font at the top, and how far into its row.
    top: usize,
    into: f32,
}

impl Place {
    /// The offset to scroll to, if the rows are laid out differently now.
    fn moved(&self, step: f32, columns: usize) -> Option<f32> {
        (self.columns != 0 && (self.step, self.columns) != (step, columns)).then(|| ((self.top / columns) as f32 + self.into) * step)
    }

    /// Notes where the rows ended up. `kept` is true when `moved` put them there.
    fn note(&mut self, step: f32, columns: usize, offset: f32, kept: bool) {
        if !kept && offset != self.offset {
            let row = (offset / step).max(0.0);
            self.top = row as usize * columns;
            self.into = row.fract();
        }
        (self.step, self.columns, self.offset) = (step, columns, offset);
    }
}

/// How a sample is drawn so it fits: its size and how many lines it gets.
fn fit(wanted: f32, ink: egui::Vec2, room: egui::Vec2, wrap: bool) -> (f32, usize) {
    let z = wanted / MEASURE;
    // A tall script must not touch the name.
    let tall = if ink.y * z > room.y { (wanted * room.y / (ink.y * z)).floor() } else { wanted };
    if ink.x * tall / MEASURE <= room.x {
        return (tall.max(LEAST), 1);
    }
    let one = (MEASURE * room.x / ink.x * 0.97).floor().min(tall);
    if wrap && one < WRAP_BELOW && wanted >= 24.0 {
        return ((one * 1.75).floor().min((wanted * 0.6).floor()).min(tall).max(LEAST), 2);
    }
    (one.max(LEAST), 1)
}

/// Whether text reads from the right.
pub(crate) fn from_right(text: &str) -> bool {
    const HEBREW: u16 = 1 << 13;
    samples::scripts_in(text) & (samples::ARABIC | HEBREW) != 0
}

impl FontApp {
    /// What a card or row shows: the person's text on one line, or something in the font's script.
    fn card_text(&self, script: u8) -> String {
        let typed = self.text.trim();
        if !typed.is_empty() {
            typed.replace(['\n', '\r'], " ")
        } else if self.view == View::List {
            samples::long_sample(script).to_owned()
        } else {
            samples::card_sample(script).to_owned()
        }
    }

    pub(crate) fn grid(&mut self, ui: &mut egui::Ui, visible: &[usize]) {
        // The scroll bar stands beside the cards, not on them.
        let width = ui.available_width() - space::S;
        let columns = grid::columns(width, self.size);
        let (w, h) = (grid::card_width(width, columns), grid::card_height(self.size));
        self.rows(ui, h + grid::GAP, columns, self.places(visible.len()), |app, ui, i, top| {
            let x = top.x + (i % columns) as f32 * (w + grid::GAP);
            let rect = Rect::from_min_size(egui::pos2(x, top.y), egui::vec2(w, h));
            match visible.get(i) {
                Some(&fam) => app.card(ui, fam, rect),
                None => crate::blank::outline(ui.painter(), rect),
            }
        });
    }

    pub(crate) fn list(&mut self, ui: &mut egui::Ui, visible: &[usize]) {
        let row = egui::vec2(ui.available_width() - space::S, grid::row_height(self.size));
        self.rows(ui, row.y, 1, self.places(visible.len()), |app, ui, i, top| {
            let rect = Rect::from_min_size(top, row);
            match visible.get(i) {
                Some(&fam) => app.row(ui, fam, rect),
                None => crate::blank::outline(ui.painter(), rect.shrink2(egui::vec2(0.0, 2.0))),
            }
        });
    }

    /// Rows that scroll and are only drawn while on screen: `add` draws font `i` in the row that
    /// starts at the given point. The last row can scroll clear of the floating bar, and the
    /// rows fade out behind it.
    fn rows(&mut self, ui: &mut egui::Ui, step: f32, columns: usize, count: usize, mut add: impl FnMut(&mut Self, &mut egui::Ui, usize, egui::Pos2)) {
        const FADE: f32 = 72.0;
        let rows = grid::row_count(count, columns);
        let moved = self.cards.place.moved(step, columns);
        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        if let Some(offset) = moved {
            area = area.vertical_scroll_offset(offset);
        }
        let area = area.show_viewport(ui, |ui, view| {
            ui.set_height(rows as f32 * step + crate::bar::ROOM);
            let first = (view.min.y / step).floor().max(0.0) as usize;
            let last = (view.max.y / step).ceil().max(0.0) as usize;
            let start = ui.max_rect().min;
            for i in grid::visible_range(first, last, columns, count) {
                add(self, ui, i, egui::pos2(start.x, start.y + (i / columns) as f32 * step));
            }
        });
        self.cards.place.note(step, columns, area.state.clamped_offset().y, moved.is_some());
        let rect = area.inner_rect;
        let (clear, paper) = (color::paper().gamma_multiply(0.0), color::paper());
        let mut fade = egui::Mesh::default();
        for (y, tint) in [(rect.bottom() - FADE, clear), (rect.bottom(), paper)] {
            fade.colored_vertex(egui::pos2(rect.left(), y), tint);
            fade.colored_vertex(egui::pos2(rect.right(), y), tint);
        }
        fade.add_triangle(0, 1, 2);
        fade.add_triangle(1, 2, 3);
        ui.painter().add(fade);
    }

    /// One card: the sample, then the name and the switch. Moving the pointer across it runs
    /// through the family's weights, marked along the bottom edge.
    fn card(&mut self, ui: &mut egui::Ui, i: usize, card: Rect) {
        let (resp, look) = self.cell(ui, i, card);
        let fill = if look.selected { color::selected() } else { color::card() };
        let line = match (look.selected || resp.has_focus(), look.lit) {
            (true, _) => color::accent(),
            (false, true) => color::ink_dim(),
            (false, false) => color::canvas_line(),
        };
        ui.painter().rect(card, radius::CARD, fill, Stroke::new(1.0, line), StrokeKind::Inside);
        let inner = card.shrink(space::M);
        let foot = Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - NAME_H), inner.max);
        let room = Rect::from_min_max(inner.min, egui::pos2(inner.right(), foot.top() - space::XS));
        let n = look.weights.len();
        let k = self.draw_sample(ui, i, &look, card, room);
        if look.lit && n > 1 {
            // Clipped by the card's own round corners.
            let bar = Rect::from_min_max(egui::pos2(card.left() + 1.0, card.bottom() - 4.0), card.max - egui::vec2(1.0, 1.0));
            let (from, to) = (bar.left() + bar.width() * k as f32 / n as f32, bar.left() + bar.width() * (k + 1) as f32 / n as f32);
            for (a, b, tint) in [(bar.left(), bar.right(), color::canvas_line()), (from, to, color::accent())] {
                let clip = Rect::from_min_max(egui::pos2(a, bar.top()), egui::pos2(b, bar.bottom()));
                ui.painter_at(clip).rect_filled(card.shrink(1.0), radius::CARD - 1.0, tint);
            }
        }
        let end = match (look.switch, look.locked) {
            (false, _) => 0.0,
            (true, false) => SWITCH_W + space::M,
            (true, true) => LOCK_W + space::M,
        };
        self.name(ui, i, foot.left_center(), foot.width() - end);
        self.finish(ui, i, &resp, &look, k, foot.right_center());
    }

    /// One row of the list: the name and the weights on top, the sample under them.
    fn row(&mut self, ui: &mut egui::Ui, i: usize, row: Rect) {
        let (resp, look) = self.cell(ui, i, row);
        if look.selected {
            ui.painter().rect(row, radius::CONTROL, color::selected(), Stroke::new(1.0, color::accent()), StrokeKind::Inside);
        } else if look.lit {
            ui.painter().rect_filled(row, radius::CONTROL, color::canvas_hover());
        } else {
            ui.painter().hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, color::canvas_line()));
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(row, radius::CONTROL, Stroke::new(1.0, color::accent()), StrokeKind::Inside);
        }
        let inner = row.shrink2(egui::vec2(space::M, space::S));
        let room = Rect::from_min_max(egui::pos2(inner.left(), inner.top() + 18.0), egui::pos2(inner.right() - LIST_END, inner.bottom()));
        let k = self.draw_sample(ui, i, &look, row, room);
        let head = egui::pos2(inner.left(), inner.top() + 9.0);
        let used = self.name(ui, i, head, room.width() * 0.6);
        let fam = &self.families[i];
        let label = if look.lit && look.weights.len() > 1 {
            look.weights[k].label.clone()
        } else {
            let n = fam.faces.len();
            format!("{n} style{}, {}", if n == 1 { "" } else { "s" }, samples::script_label(fam.script()))
        };
        let label = one_line(ui.ctx(), &label, size::SECONDARY, room.width() - used - 10.0);
        ui.painter().galley(head + egui::vec2(used + 10.0, -label.size().y / 2.0), label, color::ink_dim());
        self.finish(ui, i, &resp, &look, k, egui::pos2(inner.right(), head.y));
    }

    /// The clickable area of a card or row, and how it stands.
    fn cell(&self, ui: &egui::Ui, i: usize, rect: Rect) -> (egui::Response, Look) {
        let fam = &self.families[i];
        let resp = ui.interact(rect, ui.scope_id().with(("font", &fam.name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let selected = self.selected.as_deref() == Some(fam.name.as_str());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &fam.name));
        let on = all_active(&self.active, &self.disabled, fam);
        let lit = ui.rect_contains_pointer(rect);
        let locked = Self::lock(fam).is_some();
        // What is off only shows its switch when it could be used, so a page of cards stays calm.
        let near = lit || selected || resp.has_focus();
        (resp, Look { selected, lit, on, locked, switch: near || (on && !locked), weights: stops(fam) })
    }

    /// Draws the sample inside `room` and returns which weight it is in. `cell` is what the
    /// pointer moves across to change it.
    fn draw_sample(&mut self, ui: &egui::Ui, i: usize, look: &Look, cell: Rect, room: Rect) -> usize {
        let rest = regular(&look.weights);
        let mut k = rest;
        if let Some(at) = ui.input(|i| i.pointer.hover_pos()).filter(|_| look.lit) {
            let n = look.weights.len();
            k = (((at.x - cell.left()) / cell.width() * n as f32).max(0.0) as usize).min(n.saturating_sub(1));
        }
        let fam = &self.families[i];
        let (faces, script) = (&fam.faces, fam.script());
        // Until a weight has loaded, the usual one stays.
        let mut own = self.loader.family(&faces[look.weights[k].face]);
        if own.is_none() && k != rest {
            k = rest;
            own = self.loader.family(&faces[look.weights[k].face]);
        }
        let face = faces[look.weights[k].face].key();
        let text = self.card_text(script);
        let ctx = ui.ctx();
        let has_all = own.as_ref().is_some_and(|f| ctx.fonts_mut(|x| x.has_glyphs(&FontId::new(MEASURE, f.clone()), &text)));
        let ink = match (&own, has_all) {
            (None, _) => color::canvas_line(),
            (_, true) => color::ink(),
            (_, false) => color::ink_muted(),
        };
        let (font, wght, key) = match own {
            Some(f) if has_all => (f, look.weights[k].wght, face),
            _ => (FontFamily::Proportional, None, format!("fallback {script}")),
        };
        if self.cards.measured != self.text {
            self.cards.inks.clear();
            self.cards.measured.clone_from(&self.text);
        }
        let size = *self.cards.inks.entry((key, wght, self.view)).or_insert_with(|| lay_out(ctx, &text, &font, wght, MEASURE).mesh_bounds.size());
        let (px, lines) = fit(self.size, size, room.size(), self.view == View::Grid);
        let mut galley = sample_galley(ctx, &text, &font, wght, px, room.width(), lines);
        let over = galley.mesh_bounds.height() / room.height();
        if lines > 1 && over > 1.0 {
            // Two lines of a tall script.
            galley = sample_galley(ctx, &text, &font, wght, (px / over).floor().max(8.0), room.width(), lines);
        }
        // Placed by the letters themselves: fonts leave very different room around them.
        let ink_box = galley.mesh_bounds;
        if ink_box.is_positive() {
            let x = if from_right(&text) { room.right() - ink_box.right() } else { room.left() - ink_box.left() };
            ui.painter_at(cell.shrink(1.0)).galley(egui::pos2(x, room.center().y - ink_box.center().y), galley, ink);
        }
        k
    }

    /// The family's name with its left middle at `at`; returns its width.
    fn name(&self, ui: &egui::Ui, i: usize, at: egui::Pos2, width: f32) -> f32 {
        let mut job = egui::text::LayoutJob::simple_singleline(self.families[i].name.clone(), FontId::new(size::BODY, theme::medium()), color::ink());
        job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
        let galley = ui.painter().layout_job(job);
        let used = galley.size().x;
        ui.painter().galley(at - egui::vec2(0.0, galley.size().y / 2.0), galley, color::ink());
        used
    }

    /// The switch, what a click does, and the menu.
    fn finish(&mut self, ui: &mut egui::Ui, i: usize, resp: &egui::Response, look: &Look, k: usize, switch: egui::Pos2) {
        let name = self.families[i].name.clone();
        let toggled = look.switch && Self::quick_switch(ui, resp.id.with("switch"), switch, look.on, Self::lock(&self.families[i]));
        if toggled {
            self.toggle(&name);
        } else if resp.clicked() {
            self.selected = if look.selected { None } else { Some(name) };
            // It opens in the weight the pointer had it in.
            self.style = look.weights.get(k).map(|s| (s.face, s.wght));
        }
        self.font_menu(resp, i);
    }

    /// A family's menu, by a right-click or a long press: its switch, its details and its collections.
    pub(crate) fn font_menu(&mut self, resp: &egui::Response, i: usize) {
        let popup = egui::Popup::context_menu(resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let name = self.families[i].name.clone();
        let locked = Self::lock(&self.families[i]).is_some();
        let on = all_active(&self.active, &self.disabled, &self.families[i]);
        widgets::menu(popup, |ui| {
            ui.set_width(crate::my_collections::MENU_WIDTH);
            ui.spacing_mut().item_spacing.y = 2.0;
            let head = |ui: &mut egui::Ui, text: &str| {
                egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(size::SECONDARY).color(color::ink_dim())).truncate());
                });
            };
            head(ui, &name);
            if locked {
                head(ui, "Needs admin to turn off");
            } else if widgets::menu_row(ui, if on { "Turn off" } else { "Turn on" }, None, color::ink()).clicked() {
                self.toggle(&name);
                ui.close();
            }
            if widgets::menu_row(ui, "Details", None, color::ink()).clicked() {
                self.selected = Some(name.clone());
                self.style = None;
                ui.close();
            }
            head(ui, "Collections");
            self.collection_menu(ui, &name);
        });
    }

    /// The switch for a family, or "Needs admin" when the system owns its files. True when the switch was clicked.
    pub(crate) fn quick_switch(ui: &mut egui::Ui, id: egui::Id, right_center: egui::Pos2, on: bool, lock: Option<&'static str>) -> bool {
        match lock {
            Some(reason) => {
                widgets::locked(ui, id, right_center, reason);
                false
            }
            None => widgets::switch(ui, id, right_center, on).on_hover_text(if on { "Turn off" } else { "Turn on" }).clicked(),
        }
    }
}

/// How a card or row stands this frame.
struct Look {
    selected: bool,
    /// Under the pointer.
    lit: bool,
    on: bool,
    /// The system owns its files.
    locked: bool,
    /// Whether its switch shows.
    switch: bool,
    weights: Vec<crate::reel::Stop>,
}

/// The sample over at most `lines` lines, ending in "…" when even that is too little.
pub(crate) fn sample_galley(ctx: &egui::Context, text: &str, font: &FontFamily, wght: Option<u16>, px: f32, width: f32, lines: usize) -> Arc<Galley> {
    let one = lay_out(ctx, text, font, wght, px);
    if one.mesh_bounds.width() <= width + 1.0 {
        return one;
    }
    let mut format = egui::TextFormat::simple(FontId::new(px, font.clone()), Color32::PLACEHOLDER);
    format.line_height = Some(px * 1.3);
    if let Some(w) = wght {
        format.coords.push(b"wght", w as f32);
    }
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap = egui::text::TextWrapping { max_width: width, max_rows: lines, break_anywhere: lines == 1, ..Default::default() };
    if from_right(text) {
        job.halign = Align2::RIGHT_TOP.x();
    }
    ctx.fonts_mut(|f| f.layout_job(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_shrink_then_wrap_then_stop() {
        let room = egui::vec2(200.0, 70.0);
        let ink = |w: f32| egui::vec2(w * MEASURE, 0.8 * MEASURE);
        assert_eq!(fit(42.0, ink(3.0), room, true), (42.0, 1), "short text keeps the chosen size");
        assert_eq!(fit(42.0, ink(8.0), room, true), (24.0, 1), "longer text shrinks to one line");
        assert_eq!(fit(42.0, ink(14.0), room, true), (22.0, 2), "then it takes two lines");
        assert_eq!(fit(42.0, ink(14.0), room, false), (LEAST, 1), "a row has only one");
        let tall = egui::vec2(MEASURE, 4.0 * MEASURE);
        assert_eq!(fit(42.0, tall, room, true), (17.0, 1), "a tall script stays off the name");
    }

    #[test]
    fn the_font_at_the_top_stays_there() {
        let mut p = Place::default();
        assert_eq!(p.moved(100.0, 4), None, "nothing to keep on the first frame");
        p.note(100.0, 4, 0.0, false);
        p.note(100.0, 4, 550.0, false); // row 5, half gone: fonts 20 to 23
        assert_eq!(p.moved(100.0, 4), None);
        assert_eq!(p.moved(200.0, 3), Some(1300.0), "font 20 is in row 6 of 3 columns");
        p.note(200.0, 3, 1300.0, true);
        assert_eq!(p.moved(100.0, 4), Some(550.0), "and back to where it was");
    }

    /// Cairo (SIL Open Font License) with only the letters of "أهلاً في".
    const CAIRO: &[u8] = include_bytes!("../assets/test/cairo-marks.ttf");

    /// Reem Kufi (SIL Open Font License) with only the letters of "هلا".
    const REEM: &[u8] = include_bytes!("../assets/test/reem-kufi-lam-alef.ttf");

    /// Every letter drawn for `text` at 40 px, with the left and right edge of its picture.
    fn drawn_in(font: &'static [u8], text: &str) -> Vec<(char, f32, f32)> {
        let ctx = egui::Context::default();
        let family = FontFamily::Name("test".into());
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("test".into(), Arc::new(egui::FontData::from_static(font)));
        fonts.families.insert(family.clone(), vec!["test".into()]);
        ctx.set_fonts(fonts);
        let mut drawn = Vec::new();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let galley = lay_out(ui.ctx(), text, &family, None, 40.0);
            drawn = galley.rows[0].glyphs.iter().filter(|g| !g.uv_rect.is_nothing()).map(|g| {
                let left = g.pos.x + g.uv_rect.offset.x;
                (g.chr, left, left + g.uv_rect.size.x)
            }).collect();
        });
        out.textures_delta.clear();
        drawn
    }

    #[test]
    fn marks_stay_on_their_letter() {
        let drawn = drawn_in(CAIRO, "أهلاً");
        let first = drawn.iter().find(|g| g.0 == 'أ').expect("drawn").1;
        assert!(drawn.len() > 2 && drawn.iter().all(|g| g.0 == 'أ' || g.1 < first), "{drawn:?}");
    }

    /// Cairo tucks "ف" over the "ي" after it; that shift used to eat the space before the word.
    #[test]
    fn arabic_words_keep_the_space_between_them() {
        let drawn = drawn_in(CAIRO, "ي في");
        let [yeh, feh, _] = drawn[..] else { panic!("{drawn:?}") };
        assert!(yeh.0 == 'ي' && feh.0 == 'ف' && yeh.1 - feh.2 > 8.0, "{drawn:?}");
    }

    /// Reem Kufi's alef has no width: it is drawn over the lam, left of the "ه".
    #[test]
    fn an_alef_over_its_lam_stays_there() {
        let drawn = drawn_in(REEM, "هلا");
        let edge = |c| drawn.iter().find(|g| g.0 == c).expect("drawn");
        assert!(edge('ا').2 <= edge('ه').1 + 2.0, "{drawn:?}");
    }

    #[test]
    fn arabic_reads_from_the_right() {
        assert!(from_right("أهلاً 123"));
        assert!(!from_right("Hello 123"));
    }
}
