//! What the reel looks like: the sentences, the guides, the name ruler and the bar underneath.
use std::sync::Arc;

use eframe::egui::{self, Color32, FontFamily, FontId, Galley, Pos2, Rect, Sense, Stroke, emath::TSTransform, epaint};

use crate::app::{FontApp, all_active};
use crate::reel::{TICK, stops};
use crate::theme::{self, color, space};
use crate::widgets;

/// Names shown on each side of the middle.
const NAMES: i64 = 14;
/// Sentences drawn on each side of the middle.
const REACH: f32 = 3.2;
/// Fonts fetched beyond the drawn ones, so they are ready when they arrive.
const AHEAD: i64 = 3;
/// Room kept beside the sentence for the guide labels.
const GUIDE_ROOM: f32 = 150.0;
/// Size the sentence is measured at before its real size is known.
pub(crate) const MEASURE: f32 = 32.0;

/// How a sentence `d` fonts from the middle looks: offset down, scale and opacity. `rest` is the
/// scale its neighbours stand at.
fn place(d: f32, gap: f32, height: f32, rest: f32) -> (f32, f32, f32) {
    let away = d.abs();
    let (near, far) = (away.min(1.0), (away - 1.0).max(0.0));
    let down = d.signum() * (near * gap + far * height * 0.15);
    let scale = (1.0 - near * (1.0 - rest)) * (1.0 - far * 0.18);
    (down, scale, (1.0 - near * 0.62 - far * 0.16).max(0.0))
}

/// A sentence ready to draw: full size for the middle, small for its neighbours.
struct Sentence {
    text: String,
    font: FontFamily,
    wght: Option<u16>,
    px: f32,
    has_all: bool,
}

pub(crate) fn lay_out(ctx: &egui::Context, text: &str, font: &FontFamily, wght: Option<u16>, size: f32) -> Arc<Galley> {
    let mut format = egui::TextFormat::simple(FontId::new(size, font.clone()), Color32::PLACEHOLDER);
    if let Some(w) = wght {
        format.coords.push(b"wght", w as f32);
    }
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.break_on_newline = false;
    ctx.fonts_mut(|f| f.layout_job(job))
}

impl FontApp {
    /// The person's text on one line (a pasted line break would push it off the middle), or a
    /// short sample in the font's own script.
    fn reel_text(&self, script: u8) -> String {
        let typed = self.text.trim();
        if typed.is_empty() { crate::samples::short_sample(script).to_owned() } else { typed.replace(['\n', '\r'], " ") }
    }

    /// The sentence of family `i` in its chosen weight, or `None` while its font loads (asks for it).
    fn sentence(&mut self, ctx: &egui::Context, i: usize, rows: Rect, wide: bool) -> Option<Sentence> {
        let fam = &self.families[i];
        let stops = stops(fam);
        let stop = stops[self.reel.stop_of(fam, &stops)].clone();
        let face = fam.faces[stop.face].clone();
        let script = fam.script();
        let text = self.reel_text(script);
        let own = self.loader.family(&face)?;
        let has_all = ctx.fonts_mut(|f| f.has_glyphs(&FontId::new(MEASURE, own.clone()), &text));
        let (font, wght) = if has_all { (own, stop.wght) } else { (FontFamily::Proportional, None) };
        if self.reel.measured != self.text {
            self.reel.widths.clear();
            self.reel.measured.clone_from(&self.text);
        }
        let key = (if has_all { face.key() } else { format!("fallback {script}") }, wght);
        let width = *self.reel.widths.entry(key).or_insert_with(|| {
            let galley = lay_out(ctx, &text, &font, wght, MEASURE);
            galley.size().x.max(galley.mesh_bounds.width())
        });
        let room = if wide { rows.width() - GUIDE_ROOM } else { rows.width() - space::L };
        let px = fit(self.reel.size, rows.height(), room, width);
        Some(Sentence { text, font, wght, px, has_all })
    }

    pub(crate) fn reel_sentences(&mut self, ui: &mut egui::Ui, rows: Rect, wide: bool, visible: &[usize]) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter_at(rows);
        let (pos, middle) = (self.reel.motion.pos, self.reel.index);
        let center = self.sentence(&ctx, visible[middle], rows, wide);
        let center_px = center.as_ref().map_or(self.reel.size, |s| s.px);
        self.reel.middle = center_px;
        let gap = (rows.height() * 0.27).max(center_px * 0.62 + 34.0);
        let from = (pos.floor() as i64 - REACH as i64 - AHEAD).max(0) as usize;
        let to = ((pos.ceil() as i64 + REACH as i64 + AHEAD).max(0) as usize).min(visible.len() - 1);
        // Nearest first, so the font in the middle is the first one asked for; drawn far to near.
        let mut order: Vec<usize> = (from..=to).collect();
        order.sort_by(|a, b| (*a as f32 - pos).abs().total_cmp(&(*b as f32 - pos).abs()));
        let mut shapes = Vec::new();
        for k in order {
            let d = k as f32 - pos;
            if d.abs() > REACH {
                let fam = &self.families[visible[k]];
                let stops = stops(fam);
                let face = fam.faces[stops[self.reel.stop_of(fam, &stops)].face].clone();
                self.loader.family(&face);
                continue;
            }
            let loading = |app: &Self| {
                let text = app.reel_text(app.families[visible[k]].script());
                Sentence { text, font: FontFamily::Proportional, wght: None, px: 46.0, has_all: false }
            };
            let (s, ready) = match self.sentence(&ctx, visible[k], rows, wide) {
                Some(s) => (s, true),
                None => (loading(self), false),
            };
            let rest = (46.0 / s.px).min(0.42);
            let (down, scale, opacity) = place(d, gap, rows.height(), rest);
            if opacity <= 0.0 {
                continue;
            }
            // Small sentences come from small glyphs, so they stay sharp and cost little to make.
            let small = s.px * rest;
            let drawn = s.px * scale;
            let size = if drawn > small * 1.5 { s.px } else { small.round().max(8.0) };
            let galley = lay_out(&ctx, &s.text, &s.font, s.wght, size);
            let z = drawn / size;
            let at = egui::pos2(rows.center().x, rows.center().y + down) - galley.size() * z / 2.0;
            let ink = match (ready, s.has_all) {
                (false, _) => color::canvas_line(),
                (true, true) => color::ink(),
                (true, false) => color::ink_muted(),
            };
            let guides = (k == middle && ready).then(|| (galley.clone(), at));
            // Mixed with the card instead of see-through: joined Arabic letters overlap and would show it.
            let ink = color::card().lerp_to_gamma(ink, opacity);
            let mut shape = epaint::TextShape::new(Pos2::ZERO, galley, ink);
            shape.transform(TSTransform::new(at.to_vec2(), z));
            shapes.push(shape);
            if let Some((galley, at)) = guides {
                let still = self.reel.motion.at_rest();
                let shown = ctx.animate_bool_with_time(ui.scope_id().with("reel guides"), still, if still { 0.15 } else { 0.0 });
                if still && s.has_all {
                    draw_guides(&painter, rows, wide, &s, &galley, at, shown);
                }
            }
        }
        for shape in shapes.into_iter().rev() {
            painter.add(shape);
        }
    }

    /// The names beside the reel, one notch each, with the middle one marked.
    pub(crate) fn reel_names(&self, ui: &egui::Ui, rect: Rect, wide: bool, lit: bool, visible: &[usize]) {
        let painter = ui.painter_at(rect);
        let (pos, mid) = (self.reel.motion.pos, rect.center().y);
        // The ends fade out, like a wheel turning away.
        let fade = |y: f32| ((y - rect.top()).min(rect.bottom() - y) / (rect.height() * 0.28)).clamp(0.0, 1.0);
        let strength = if lit { 1.0 } else { 0.55 };
        const NOTCH: f32 = 6.0;
        let mut y = rect.top() + (mid - rect.top() - pos * TICK).rem_euclid(NOTCH);
        while y < rect.bottom() {
            painter.hline(rect.right() - 16.0..=rect.right(), y, Stroke::new(1.0, color::ink_dim().gamma_multiply(fade(y) * strength)));
            y += NOTCH;
        }
        painter.rect_filled(Rect::from_min_max(egui::pos2(rect.right() - 30.0, mid - 1.5), egui::pos2(rect.right(), mid + 1.5)), 1.0, color::accent());
        if !wide {
            return;
        }
        let here = pos.round() as i64;
        for k in (here - NAMES).max(0)..=(here + NAMES).min(visible.len() as i64 - 1) {
            let y = mid + (k as f32 - pos) * TICK;
            let alpha = fade(y);
            if alpha <= 0.0 {
                continue;
            }
            let ink = if k as usize == self.reel.index { color::ink() } else { color::ink_dim() };
            let galley = one_line(ui.ctx(), &self.families[visible[k as usize]].name, theme::size::SECONDARY, rect.width() - 46.0);
            let at = egui::pos2(rect.right() - 38.0 - galley.size().x, y - galley.size().y / 2.0);
            painter.galley(at, galley, ink.gamma_multiply(alpha));
        }
    }

    /// Under the reel: the name, its weights, Details, Keep and the switch.
    pub(crate) fn reel_bar(&mut self, ui: &mut egui::Ui, bar: Rect, wide: bool, i: usize) {
        ui.painter().hline(bar.x_range(), bar.top(), Stroke::new(1.0, color::canvas_line()));
        let fam = &self.families[i];
        let (name, lock) = (fam.name.clone(), Self::lock(fam));
        let on = all_active(&self.active, &self.disabled, fam);
        let stops = stops(fam);
        let chosen = self.reel.stop_of(fam, &stops);
        let mid = bar.center().y;
        let id = ui.scope_id().with("reel bar");

        let switch_at = egui::pos2(bar.right() - space::L, mid);
        if Self::quick_switch(ui, id.with("switch"), switch_at, on, lock) {
            self.toggle(&name);
        }
        let button = Rect::from_min_max(egui::pos2(bar.right() - if wide { 232.0 } else { 146.0 }, bar.top()), egui::pos2(bar.right() - 72.0, bar.bottom()));
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(button).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let kept = self.reel.kept.iter().any(|k| k.family == name);
        let hint = if kept { "Take it out of the comparison (Space)" } else { "Put it aside to compare (Space)" };
        if widgets::paper_toggle(&mut right, if kept { "Kept" } else { "Keep" }, kept).on_hover_text(hint).clicked() {
            self.keep(i, ui.input(|i| i.time));
        }
        // In a narrow window a click on the sentence still opens them.
        if wide && widgets::paper_button(&mut right, "Details").clicked() {
            self.open_reel_details(i);
        }

        const DOT: f32 = 26.0;
        const LABEL_W: f32 = 110.0;
        let room = button.left() - bar.left() - space::L - space::M;
        let dots_w = if stops.len() > 1 { stops.len() as f32 * DOT + space::M } else { 0.0 };
        // The name comes first; the weights and their label show when there is room for them.
        let show_dots = dots_w > 0.0 && room - dots_w >= 140.0;
        let show_label = room - dots_w - LABEL_W >= 140.0;
        let taken = if show_dots { dots_w } else { 0.0 } + if show_label { LABEL_W } else { 0.0 };
        let galley = one_line(ui.ctx(), &name, theme::size::DETAIL, room - taken);
        let mut x = bar.left() + space::L;
        let next = x + galley.size().x + space::M;
        ui.painter().galley(egui::pos2(x, mid - galley.size().y / 2.0), galley, color::ink());
        x = next;
        if show_dots {
            for (k, stop) in stops.iter().enumerate() {
                let cell = Rect::from_center_size(egui::pos2(x + DOT / 2.0, mid), egui::vec2(DOT, DOT));
                x += DOT;
                let resp = ui.interact(cell, id.with(("weight", k)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&stop.label);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, k == chosen, &stop.label));
                if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(cell.shrink(1.0), 6.0, color::canvas_hover());
                }
                let fill = if k == chosen { color::accent() } else { color::ink_muted().gamma_multiply(0.45) };
                ui.painter().rect_filled(Rect::from_center_size(cell.center(), egui::vec2(18.0, 4.0)), 2.0, fill);
                if resp.clicked() {
                    self.reel.weights.insert(name.clone(), k);
                }
            }
            x += space::S;
        }
        if show_label && let Some(stop) = stops.get(chosen) {
            let galley = one_line(ui.ctx(), &stop.label, theme::size::BODY, LABEL_W);
            ui.painter().galley(egui::pos2(x, mid - galley.size().y / 2.0), galley, color::ink_dim());
        }
    }
}

/// The size a sentence is drawn at: what was asked, unless it would not fit the height or width.
fn fit(asked: f32, height: f32, room: f32, width_at_measure: f32) -> f32 {
    let by_width = room * 0.94 * MEASURE / width_at_measure.max(1.0);
    asked.min(height * 0.42).min(by_width).max(12.0).floor()
}

/// How far down the first line stands.
pub(crate) fn baseline(galley: &Galley) -> f32 {
    galley.rows.first().and_then(|row| row.glyphs.first().map(|g| row.pos.y + g.pos.y)).unwrap_or(0.0)
}

/// One line of the interface font, cut with an ellipsis at `width`.
pub(crate) fn one_line(ctx: &egui::Context, text: &str, size: f32, width: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(size), Color32::PLACEHOLDER);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    ctx.fonts_mut(|f| f.layout_job(job))
}

/// Baseline, x-height and cap height of the sentence standing in the middle, measured from the
/// letters themselves. Only the baseline for a sentence without Latin letters.
fn draw_guides(painter: &egui::Painter, rows: Rect, wide: bool, s: &Sentence, galley: &Galley, at: Pos2, shown: f32) {
    let Some(row) = galley.rows.first() else { return };
    let Some(first) = row.glyphs.first() else { return };
    let base = at.y + row.pos.y + first.pos.y;
    let mut lines = vec![("baseline", 0.0)];
    if s.text.chars().any(|c| c.is_ascii_alphabetic()) {
        let letters = lay_out(painter.ctx(), "xH", &s.font, s.wght, s.px);
        for (g, label) in letters.rows.first().iter().flat_map(|r| r.glyphs.iter()).zip(["x-height", "cap height"]) {
            lines.push((label, -g.uv_rect.offset.y));
        }
    }
    let mut last = f32::NEG_INFINITY;
    let mut last_label = f32::NEG_INFINITY;
    for (label, up) in lines {
        // Two lines closer than this would only blur into one.
        if up - last < 6.0 {
            continue;
        }
        last = up;
        let y = base - up;
        painter.hline(rows.x_range(), y, Stroke::new(1.0, color::accent().gamma_multiply(0.45 * shown)));
        if wide && up - last_label >= theme::size::META + 2.0 {
            last_label = up;
            let font = FontId::new(theme::size::META, theme::mono());
            painter.text(egui::pos2(rows.left(), y - 1.0), egui::Align2::LEFT_BOTTOM, label, font, color::accent().gamma_multiply(shown));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sentence_fits_its_room() {
        assert_eq!(fit(150.0, 1000.0, 2000.0, 100.0), 150.0);
        assert_eq!(fit(150.0, 200.0, 2000.0, 100.0), 84.0, "a low window");
        assert_eq!(fit(150.0, 1000.0, 400.0, 320.0), 37.0, "a long sentence");
        assert_eq!(fit(150.0, 1000.0, 10.0, 5000.0), 12.0, "never too small to see");
        assert!(fit(150.0, 1000.0, 400.0, 0.0).is_finite());
    }

    #[test]
    fn the_middle_is_full_and_neighbours_shrink_away() {
        assert_eq!(place(0.0, 150.0, 600.0, 0.4), (0.0, 1.0, 1.0));
        let (down, scale, alpha) = place(1.0, 150.0, 600.0, 0.4);
        assert_eq!(down, 150.0);
        assert!((scale - 0.4).abs() < 1e-6 && (alpha - 0.38).abs() < 1e-6);
        assert_eq!(place(-1.0, 150.0, 600.0, 0.4).0, -150.0);
        assert!(place(3.2, 150.0, 600.0, 0.4).2 < 0.04);
    }
}
